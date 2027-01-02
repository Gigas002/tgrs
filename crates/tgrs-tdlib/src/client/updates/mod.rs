use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use tdlib_rs::enums::{AuthorizationState, BlockList, ChatList, NotificationType, Update};
use tokio::sync::mpsc::UnboundedSender;

use tgrs_core::client::ConnectionState;
pub use tgrs_core::client::Notification;
use tgrs_core::model::{ChatPosition, ChatRecord};
use tgrs_core::store::Store;

use crate::convert::{
    activity_kind_from_td, apply_message_content, basic_group_full_record_from_td,
    basic_group_record_from_td, chat_position_from_td, chat_record_from_td, draft_text,
    file_progress_from_td, is_chat_muted, media_file_from_td, message_entry_from_td,
    message_sender_from_td, message_topic_from_td, reactions_from_td, sign_in_alert_from_td,
    supergroup_full_record_from_td, supergroup_record_from_td, topic_info_from_td,
    topic_state_from_td, user_full_record_from_td, user_record_from_td, user_status_from_td,
};

/// Minimum gap between two [`Notification::ChatListChanged`] (~1 frame at 60fps).
const CHAT_LIST_INTERVAL: Duration = Duration::from_millis(16);

/// Coalesces bursts of chat list changes into at most one notification per interval.
struct Throttle {
    last: Instant,
    pending: bool,
}

impl Throttle {
    fn new() -> Self {
        Self {
            last: Instant::now(),
            pending: false,
        }
    }

    fn request(&mut self, notify: &UnboundedSender<Notification>) {
        self.pending = true;
        self.flush(notify);
    }

    fn flush(&mut self, notify: &UnboundedSender<Notification>) {
        if self.pending && self.last.elapsed() >= CHAT_LIST_INTERVAL {
            let _ = notify.send(Notification::ChatListChanged);
            self.last = Instant::now();
            self.pending = false;
        }
    }
}

/// Receives TDLib updates until `can_quit` is set, applying them to `store`.
pub(super) async fn run(
    store: Arc<Store>,
    auth_tx: UnboundedSender<AuthorizationState>,
    can_quit: Arc<AtomicBool>,
    notify: UnboundedSender<Notification>,
) {
    tracing::info!("Starting handling updates from TDLib");
    let mut throttle = Throttle::new();

    while !can_quit.load(Ordering::Acquire) {
        match tdlib_rs::receive() {
            Some((update, _client_id)) => {
                apply(&store, update, &auth_tx, &notify, &mut throttle).await;
                throttle.flush(&notify);
                // Let the runtime schedule other tasks (main loop, I/O) during TDLib bursts.
                tokio::task::yield_now().await;
            }
            None => {
                // No updates available, sleep briefly to avoid busy-wait loop
                tokio::time::sleep(Duration::from_millis(10)).await;
                throttle.flush(&notify);
            }
        }
    }
}

/// Puts the final `message` in place of the one with the temporary `old_id`.
fn replace_sent_message(
    store: &Store,
    old_id: i64,
    message: &tdlib_rs::types::Message,
    notify: &UnboundedSender<Notification>,
) {
    let entry = message_entry_from_td(message);
    if store.open_chat_messages().replace_message(old_id, entry) {
        let _ = notify.send(Notification::OpenChatMessageAdded(message.id));
    }
}

/// Updates a chat known to the store; updates for unknown chats are dropped.
fn with_chat(store: &Store, chat_id: i64, f: impl FnOnce(&mut ChatRecord)) -> bool {
    match store.chats().get_mut(&chat_id) {
        Some(chat) => {
            f(chat);
            true
        }
        None => false,
    }
}

async fn apply(
    store: &Store,
    update: Update,
    auth_tx: &UnboundedSender<AuthorizationState>,
    notify: &UnboundedSender<Notification>,
    throttle: &mut Throttle,
) {
    let open_chat_id = store.open_chat_id().as_i64();
    match update {
        Update::MessageSendSucceeded(update) => {
            tracing::info!("Message sent: {:?}", update.message.id);
            if update.message.chat_id == open_chat_id {
                replace_sent_message(store, update.old_message_id, &update.message, notify);
            }
        }
        Update::MessageSendFailed(update) => {
            tracing::warn!("Message not sent: {}", update.error.message);
            if update.message.chat_id == open_chat_id {
                replace_sent_message(store, update.old_message_id, &update.message, notify);
            }
        }
        Update::MessageSendAcknowledged(update) => {
            store.set_last_acknowledged_message_id(update.message_id);
        }
        Update::AuthorizationState(update) => {
            let _ = auth_tx.send(update.authorization_state);
        }
        Update::ConnectionState(update) => {
            let state = match update.state {
                tdlib_rs::enums::ConnectionState::WaitingForNetwork => {
                    ConnectionState::WaitingForNetwork
                }
                tdlib_rs::enums::ConnectionState::ConnectingToProxy => {
                    ConnectionState::ConnectingToProxy
                }
                tdlib_rs::enums::ConnectionState::Connecting => ConnectionState::Connecting,
                tdlib_rs::enums::ConnectionState::Updating => ConnectionState::Updating,
                tdlib_rs::enums::ConnectionState::Ready => ConnectionState::Connected,
            };
            let _ = notify.send(Notification::ConnectionStateChanged(state));
        }
        Update::User(update) => {
            let user = user_record_from_td(&update.user);
            store.users().insert(user.id, user);
        }
        Update::File(update) => {
            let progress = file_progress_from_td(&update.file);
            if store.apply_file_progress(&progress) {
                let _ = notify.send(Notification::TransferChanged(update.file.id));
            }
        }
        Update::UnconfirmedSession(update) => {
            if let Some(alert) = update.session.as_ref().and_then(sign_in_alert_from_td) {
                let _ = notify.send(Notification::NewSignIn(alert));
            }
        }
        Update::UserStatus(update) => {
            if let Some(user) = store.users().get_mut(&update.user_id) {
                user.status = user_status_from_td(&update.status);
            }
        }
        Update::BasicGroup(update) => {
            let group = basic_group_record_from_td(&update.basic_group);
            store.basic_groups().insert(group.id, group);
        }
        Update::Supergroup(update) => {
            let group = supergroup_record_from_td(&update.supergroup);
            store.supergroups().insert(group.id, group);
        }
        Update::NewChat(update) => {
            store.upsert_chat(chat_record_from_td(&update.chat));
            throttle.request(notify);
        }
        Update::ChatTitle(update) => {
            if with_chat(store, update.chat_id, |chat| chat.title = update.title) {
                throttle.request(notify);
            }
        }
        Update::ChatPhoto(update) => {
            with_chat(store, update.chat_id, |chat| {
                chat.photo = update.photo.as_ref().map(|p| media_file_from_td(&p.small));
            });
        }
        Update::ChatLastMessage(update) => {
            let last_message = update.last_message.as_ref().map(message_entry_from_td);
            let positions: Vec<ChatPosition> =
                update.positions.iter().map(chat_position_from_td).collect();
            let changed = with_chat(store, update.chat_id, |chat| {
                chat.last_message = last_message;
                store.set_chat_positions(chat, positions);
            });
            if changed {
                throttle.request(notify);
            }
        }
        Update::ChatPosition(update) if is_indexed(&update.position.list) => {
            let next = chat_position_from_td(&update.position);
            let changed = with_chat(store, update.chat_id, |chat| {
                let mut positions: Vec<ChatPosition> = Vec::new();
                if next.order != 0 {
                    positions.push(next.clone());
                }
                positions.extend(
                    chat.positions
                        .iter()
                        .filter(|p| p.list != next.list)
                        .cloned(),
                );
                store.set_chat_positions(chat, positions);
            });
            if changed {
                throttle.request(notify);
            }
        }
        Update::ChatReadInbox(update) => {
            let changed = with_chat(store, update.chat_id, |chat| {
                chat.last_read_inbox_message_id = update.last_read_inbox_message_id;
                chat.unread_count = update.unread_count;
            });
            if changed {
                throttle.request(notify);
            }
        }
        Update::ChatReadOutbox(update) => {
            let changed = with_chat(store, update.chat_id, |chat| {
                chat.last_read_outbox_message_id = update.last_read_outbox_message_id;
            });
            if changed {
                throttle.request(notify);
            }
        }
        Update::ChatUnreadMentionCount(update) => {
            with_chat(store, update.chat_id, |chat| {
                chat.unread_mention_count = update.unread_mention_count;
            });
        }
        Update::MessageMentionRead(update) => {
            with_chat(store, update.chat_id, |chat| {
                chat.unread_mention_count = update.unread_mention_count;
            });
        }
        Update::ChatUnreadReactionCount(update) => {
            with_chat(store, update.chat_id, |chat| {
                chat.unread_reaction_count = update.unread_reaction_count;
            });
        }
        Update::MessageUnreadReactions(update) => {
            with_chat(store, update.chat_id, |chat| {
                chat.unread_reaction_count = update.unread_reaction_count;
            });
        }
        Update::ChatDraftMessage(update) => {
            let draft = draft_text(update.draft_message.as_ref());
            let positions: Vec<ChatPosition> =
                update.positions.iter().map(chat_position_from_td).collect();
            with_chat(store, update.chat_id, |chat| {
                chat.draft = draft;
                store.set_chat_positions(chat, positions);
            });
        }
        Update::ChatNotificationSettings(update) => {
            let muted = is_chat_muted(&update.notification_settings);
            let changed = with_chat(store, update.chat_id, |chat| {
                chat.is_muted = muted;
            });
            if changed {
                throttle.request(notify);
            }
        }
        Update::ChatIsMarkedAsUnread(update) => {
            let changed = with_chat(store, update.chat_id, |chat| {
                chat.is_marked_as_unread = update.is_marked_as_unread;
            });
            if changed {
                throttle.request(notify);
            }
        }
        Update::ChatBlockList(update) => {
            let blocked = update.block_list == Some(BlockList::Main);
            with_chat(store, update.chat_id, |chat| {
                chat.is_blocked = blocked;
            });
        }
        Update::UserFullInfo(update) => {
            store.users_full_info().insert(
                update.user_id,
                user_full_record_from_td(&update.user_full_info),
            );
        }
        Update::BasicGroupFullInfo(update) => {
            store.basic_groups_full_info().insert(
                update.basic_group_id,
                basic_group_full_record_from_td(&update.basic_group_full_info),
            );
        }
        Update::SupergroupFullInfo(update) => {
            store.supergroups_full_info().insert(
                update.supergroup_id,
                supergroup_full_record_from_td(&update.supergroup_full_info),
            );
        }
        Update::NewMessage(update) if update.message.chat_id == open_chat_id => {
            let message = update.message;
            let entry = message_entry_from_td(&message);
            let topic = message.topic_id.as_ref().and_then(message_topic_from_td);
            if store.add_open_chat_topic_message(topic, &entry) {
                let _ = notify.send(Notification::OpenChatTopicsChanged);
            }
            if !store.shows_message_topic(topic) {
                return;
            }
            store
                .open_chat_messages()
                .insert_messages(std::iter::once(entry));
            let _ = notify.send(Notification::OpenChatMessageAdded(message.id));
            tokio::task::yield_now().await;
        }
        Update::MessageContent(update) if update.chat_id == open_chat_id => {
            if let Some(entry) = store
                .open_chat_messages()
                .get_message_mut(update.message_id)
            {
                apply_message_content(entry, &update.new_content);
                entry.set_is_edited(true);
                let _ = notify.send(Notification::OpenChatMessageChanged(update.message_id));
            }
        }
        Update::MessageIsPinned(update) if update.chat_id == open_chat_id => {
            if let Some(entry) = store
                .open_chat_messages()
                .get_message_mut(update.message_id)
            {
                entry.set_is_pinned(update.is_pinned);
            }
            let _ = notify.send(Notification::OpenChatPinsChanged);
        }
        Update::MessageContentOpened(update) => {
            let [is_shown, is_listed] = store.hear(update.chat_id, update.message_id);
            if is_shown {
                let _ = notify.send(Notification::OpenChatMessageChanged(update.message_id));
            }
            if is_listed {
                throttle.request(notify);
            }
        }
        Update::MessageInteractionInfo(update) if update.chat_id == open_chat_id => {
            if let Some(entry) = store
                .open_chat_messages()
                .get_message_mut(update.message_id)
            {
                entry.set_reactions(reactions_from_td(update.interaction_info.as_ref()));
                let _ = notify.send(Notification::OpenChatMessageChanged(update.message_id));
            }
        }
        Update::DeleteMessages(update) if update.chat_id == open_chat_id => {
            if update.from_cache {
                tracing::debug!(
                    chat_id = update.chat_id,
                    count = update.message_ids.len(),
                    "DeleteMessages from TDLib's cache, keeping them"
                );
                return;
            }
            tracing::info!(
                chat_id = update.chat_id,
                count = update.message_ids.len(),
                "DeleteMessages: removing messages from open chat"
            );
            let mut messages = store.open_chat_messages();
            for id in &update.message_ids {
                messages.remove_message(*id);
            }
            drop(messages);
            throttle.request(notify);
        }
        Update::NotificationGroup(update) => {
            for notification in update.added_notifications {
                if let NotificationType::NewMessage(new) = notification.r#type {
                    let entry = message_entry_from_td(&new.message);
                    let alert = store.message_alert(
                        new.message.chat_id,
                        &entry,
                        new.show_preview,
                        notification.is_silent,
                    );
                    let _ = notify.send(Notification::NewMessage(alert));
                }
            }
        }
        Update::ChatAction(update) => {
            let topic = update.topic_id.as_ref().and_then(message_topic_from_td);
            let open = store.set_chat_activity(
                update.chat_id,
                message_sender_from_td(&update.sender_id),
                topic,
                activity_kind_from_td(&update.action),
                std::time::Instant::now(),
            );
            if open {
                let _ = notify.send(Notification::OpenChatActivityChanged);
            }
        }
        Update::UnreadMessageCount(update) if update.chat_list == ChatList::Main => {
            let _ = notify.send(Notification::UnreadCountChanged(
                update.unread_unmuted_count,
            ));
        }
        Update::ForumTopicInfo(update) => {
            let changed = store.set_open_chat_topic_info(&topic_info_from_td(&update.info));
            if changed {
                let _ = notify.send(Notification::OpenChatTopicsChanged);
            }
        }
        Update::ForumTopic(update) => {
            let changed = store.update_open_chat_topic(&topic_state_from_td(&update));
            if changed {
                let _ = notify.send(Notification::OpenChatTopicsChanged);
            }
        }
        _ => {}
    }
}

/// Whether a chat list is kept ordered in the store: the main one and the archive.
fn is_indexed(list: &ChatList) -> bool {
    matches!(list, ChatList::Main | ChatList::Archive)
}

#[cfg(test)]
mod tests;
