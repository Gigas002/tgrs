//! Update state machine (`pts`/`qts`/`date`/`seq`) applying Telegram updates to
//! both [`tgrs_core::store::Store`] and [`crate::db::EngineDb`].

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use tgrs_core::client::Notification;
use tgrs_core::model::{
    ActivityKind, ChatPosition, ChatRecord, MediaKind, MessageEntry, MessageTopicRef, Reaction,
    SignInAlert, TdChatList, TdMessageSender, TopicInfoUpdate, TopicStateUpdate, UserRecord,
    UserStatusKind,
};
use tgrs_core::store::Store;

use crate::db::{DbError, EngineDb, HistoryGap, MAX_CHANNEL_CHAT_ID, UpdateState};
use crate::order;

#[cfg(test)]
mod tests;

/// Normalized update event delivered from MTProto (or replayed from a transcript).
#[derive(Debug, Clone)]
pub enum EngineUpdate {
    /// User profile added or updated.
    User(UserRecord),
    /// User online / last-seen presence changed.
    UserStatus {
        /// User identifier.
        user_id: i64,
        /// New presence status.
        status: UserStatusKind,
    },
    /// Full chat snapshot added or updated.
    Chat(ChatRecord),
    /// Chat's list positions (Main/Archive/Folder, order, pin) changed.
    ChatPositions {
        /// Chat identifier.
        chat_id: i64,
        /// Replacement positions.
        positions: Vec<ChatPosition>,
    },
    /// Chat's last message and/or positions updated.
    ChatLastMessage {
        /// Chat identifier.
        chat_id: i64,
        /// New latest message, if any.
        last_message: Option<MessageEntry>,
        /// Replacement positions (if non-empty).
        positions: Vec<ChatPosition>,
    },
    /// Incoming messages read up to `last_read_inbox_message_id`.
    ChatReadInbox {
        /// Chat identifier.
        chat_id: i64,
        /// Last read incoming message id.
        last_read_inbox_message_id: i64,
        /// Remaining unread count.
        unread_count: i32,
    },
    /// Outgoing messages read up to `last_read_outbox_message_id`.
    ChatReadOutbox {
        /// Chat identifier.
        chat_id: i64,
        /// Last read outgoing message id.
        last_read_outbox_message_id: i64,
    },
    /// Unread mention count changed.
    ChatUnreadMentionCount {
        /// Chat identifier.
        chat_id: i64,
        /// New unread mention count.
        unread_mention_count: i32,
    },
    /// Chat explicitly marked or unmarked as unread.
    ChatMarkedAsUnread {
        /// Chat identifier.
        chat_id: i64,
        /// Marked-unread flag.
        is_marked_as_unread: bool,
    },
    /// Chat mute state changed.
    ChatMuted {
        /// Chat identifier.
        chat_id: i64,
        /// True when muted.
        is_muted: bool,
    },
    /// Chat pinned/unpinned inside a list (`UpdateDialogPinned`).
    ChatPinned {
        /// Chat identifier.
        chat_id: i64,
        /// Target list (`Main`, `Archive`, or custom folder).
        list: TdChatList,
        /// New pinned state.
        is_pinned: bool,
    },
    /// Pinned chat ordering replaced inside a list (`UpdatePinnedDialogs`).
    PinnedChatsReordered {
        /// Target list (`Main`, `Archive`, or custom folder).
        list: TdChatList,
        /// Ordered chat ids from top to bottom.
        chat_ids: Vec<i64>,
    },
    /// Chat moved between folders such as Main <-> Archive (`UpdateFolderPeers`).
    ChatFolderMoved {
        /// Chat identifier.
        chat_id: i64,
        /// Destination list (`Main` or `Archive` or `Folder`).
        list: TdChatList,
    },
    /// Chat blocked/unblocked (`UpdatePeerBlocked`).
    ChatBlocked {
        /// Chat identifier.
        chat_id: i64,
        /// True when blocked.
        is_blocked: bool,
    },
    /// Chat title changed live (`UpdateChat` / `UpdateChannel`).
    ChatTitleChanged {
        /// Chat identifier.
        chat_id: i64,
        /// Updated title.
        title: String,
    },
    /// Forum topic pinned/unpinned (`UpdatePinnedForumTopic`).
    TopicPinned {
        /// Forum chat identifier.
        chat_id: i64,
        /// Forum topic identifier.
        topic_id: i32,
        /// New pinned state.
        is_pinned: bool,
    },
    /// Forum topic incoming messages read (`UpdateReadHistoryInbox` with `top_msg_id`).
    TopicReadInbox {
        /// Forum chat identifier.
        chat_id: i64,
        /// Forum topic identifier.
        topic_id: i32,
        /// Last read incoming message id.
        last_read_inbox_message_id: i64,
        /// Remaining unread messages in this topic.
        unread_count: i32,
    },
    /// Forum topic mute state changed (`UpdateNotifySettings` for `NotifyForumTopic`).
    TopicMuted {
        /// Forum chat identifier.
        chat_id: i64,
        /// Forum topic identifier.
        topic_id: i32,
        /// True when muted.
        is_muted: bool,
    },
    /// Chat or forum-topic draft updated.
    ChatDraft {
        /// Chat identifier.
        chat_id: i64,
        /// Forum topic id, or `None` for chat-level draft.
        topic_id: Option<i32>,
        /// New draft text (empty clears).
        draft: String,
    },
    /// A new message arrived in `chat_id`.
    NewMessage {
        /// Chat identifier.
        chat_id: i64,
        /// Forum topic reference, if applicable.
        topic: Option<MessageTopicRef>,
        /// The new message.
        message: MessageEntry,
        /// Optional MTProto `pts` value for gap detection.
        pts: Option<i32>,
        /// Number of `pts` events consumed by this update.
        pts_count: i32,
        /// True when message should not sound an alert.
        silent: bool,
        /// Optional new main-list sort order (defaults to message timestamp if `None`).
        chat_order: Option<i64>,
    },
    /// An existing message was edited in place.
    MessageEdited {
        /// Chat identifier.
        chat_id: i64,
        /// Updated message entry.
        message: MessageEntry,
        /// Optional MTProto `pts`.
        pts: Option<i32>,
        /// Number of `pts` events consumed.
        pts_count: i32,
    },
    /// One or more messages were deleted.
    MessagesDeleted {
        /// Chat identifier.
        chat_id: i64,
        /// Deleted message ids.
        message_ids: Vec<i64>,
        /// Optional MTProto `pts`.
        pts: Option<i32>,
        /// Number of `pts` events consumed.
        pts_count: i32,
    },
    /// Messages of users or basic groups were deleted. Telegram doesn't name their chats.
    AccountMessagesDeleted {
        /// Deleted message ids.
        message_ids: Vec<i64>,
    },
    /// Voice or round video messages were played, by the user on another device or by someone they
    /// were sent to.
    MessagesHeard {
        /// Chat identifier; Telegram names only channels and supergroups.
        chat_id: Option<i64>,
        /// Ids of the messages, and of others that were read in another way.
        message_ids: Vec<i64>,
    },
    /// A message was pinned or unpinned.
    MessagePinned {
        /// Chat identifier.
        chat_id: i64,
        /// Message id.
        message_id: i64,
        /// New pinned state.
        is_pinned: bool,
    },
    /// A message's reaction list changed.
    MessageReactions {
        /// Chat identifier.
        chat_id: i64,
        /// Message id.
        message_id: i64,
        /// Replacement reactions.
        reactions: Vec<Reaction>,
    },
    /// Forum topic metadata created or changed.
    TopicInfo(TopicInfoUpdate),
    /// Forum topic state (pin, read, mute, draft) changed.
    TopicState(TopicStateUpdate),
    /// Someone started or stopped typing/recording in a chat.
    ChatActivity {
        /// Chat identifier.
        chat_id: i64,
        /// Active sender.
        sender: TdMessageSender,
        /// Optional forum topic.
        topic: Option<MessageTopicRef>,
        /// Activity kind (`None` cancels).
        kind: Option<ActivityKind>,
    },
    /// Unconfirmed login from another device.
    NewSignIn(SignInAlert),
}

/// Groups `(chat_id, message_id)` pairs by chat, each message once.
fn by_chat(found: Vec<(i64, i64)>) -> BTreeMap<i64, Vec<i64>> {
    let mut chats: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
    for (chat_id, id) in found {
        let ids = chats.entry(chat_id).or_default();
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    chats
}

/// The files that are a message's own. Stickers and GIFs aren't: other messages show the same.
fn own_files(message: &MessageEntry) -> Vec<i32> {
    let Some(media) = message.media() else {
        return Vec::new();
    };
    if matches!(media.kind, MediaKind::Sticker | MediaKind::Animation) {
        return Vec::new();
    }
    let others = media.preview.iter().chain(&media.thumbnail);
    std::iter::once(&media.file)
        .chain(others)
        .map(|file| file.id)
        .collect()
}

/// Result of applying one [`EngineUpdate`].
#[derive(Debug, Default)]
pub struct UpdateOutcome {
    /// UI notifications produced by this update.
    pub notifications: Vec<Notification>,
    /// True if a `pts` gap was detected (`incoming_pts > local_pts + pts_count`),
    /// signalling the caller to invoke `updates.getDifference`.
    pub gap_detected: bool,
    /// Files of deleted messages, for the caller to delete from the cache.
    pub removed_files: Vec<i32>,
}

/// Applies [`EngineUpdate`] events into [`Store`] and [`EngineDb`] while tracking
/// `pts` watermarks and unmuted main-list unread totals.
#[derive(Debug, Clone)]
pub struct UpdateApplier {
    store: Arc<Store>,
    db: EngineDb,
    state: Arc<Mutex<UpdateState>>,
    last_unread_total: Arc<Mutex<Option<i32>>>,
}

impl UpdateApplier {
    /// Creates an applier with an initial persisted `state`.
    pub fn new(store: Arc<Store>, db: EngineDb, initial_state: UpdateState) -> Self {
        Self {
            store,
            db,
            state: Arc::new(Mutex::new(initial_state)),
            last_unread_total: Arc::new(Mutex::new(None)),
        }
    }

    /// Returns the current in-memory update watermark.
    pub fn state(&self) -> UpdateState {
        *self.state.lock().unwrap()
    }

    /// Replaces the tracked watermark (e.g. after `updates.getDifference`) and persists it.
    pub async fn set_state(&self, next: UpdateState) -> Result<(), DbError> {
        *self.state.lock().unwrap() = next;
        self.db.save_update_state(next).await
    }

    /// Checks `pts` progression; returns `(already_applied, gap_detected)`.
    async fn advance_pts(
        &self,
        chat_id: i64,
        topic_id: i32,
        incoming_pts: Option<i32>,
        pts_count: i32,
        message_id: Option<i64>,
    ) -> Result<(bool, bool), DbError> {
        let Some(pts) = incoming_pts else {
            return Ok((false, false));
        };
        let count = pts_count.max(0);
        let (already_applied, gap_detected, next_state) = {
            let mut st = self.state.lock().unwrap();
            if st.pts == 0 {
                st.pts = pts;
                (false, false, *st)
            } else if pts <= st.pts {
                (true, false, *st)
            } else if st.pts.checked_add(count) == Some(pts) {
                st.pts = pts;
                (false, false, *st)
            } else {
                // Gap detected: record the jump and advance watermark once gap is tracked.
                st.pts = pts;
                (false, true, *st)
            }
        };
        if !already_applied {
            self.db.save_update_state(next_state).await?;
            if gap_detected && let Some(mid) = message_id {
                self.db
                    .record_history_gap(HistoryGap {
                        chat_id,
                        topic_id,
                        min_id: 0,
                        max_id: mid,
                    })
                    .await?;
            }
        }
        Ok((already_applied, gap_detected))
    }

    /// Which chats that aren't channels have the messages: by the database, the open chat and the
    /// chat list.
    async fn chats_of(&self, message_ids: &[i64]) -> Result<BTreeMap<i64, Vec<i64>>, DbError> {
        let mut found = self.db.find_account_messages(message_ids).await?;
        let open = self.store.open_chat_id_i64();
        if open > MAX_CHANNEL_CHAT_ID {
            let messages = self.store.open_chat_messages();
            let known = message_ids
                .iter()
                .filter(|&&id| messages.get_message(id).is_some());
            found.extend(known.map(|&id| (open, id)));
        }
        found.extend(self.store.chats().iter().filter_map(|(&chat_id, chat)| {
            let id = chat.last_message.as_ref()?.id();
            (chat_id > MAX_CHANNEL_CHAT_ID && message_ids.contains(&id)).then_some((chat_id, id))
        }));
        Ok(by_chat(found))
    }

    /// Forgets the messages whose auto-delete timer has run out at `now` (unix time), which
    /// Telegram also reports as deleted, but only with a connection.
    pub async fn forget_expired(&self, now: i64) -> Result<UpdateOutcome, DbError> {
        let is_expired = |message: &MessageEntry| {
            message
                .expires_at()
                .is_some_and(|expires_at| i64::from(expires_at) <= now)
        };
        let mut found = self.db.expired_messages(now).await?;
        let open = self.store.open_chat_id_i64();
        let messages = self.store.open_chat_messages().ordered_messages();
        found.extend(
            messages
                .iter()
                .filter(|m| is_expired(m))
                .map(|m| (open, m.id())),
        );
        found.extend(self.store.chats().iter().filter_map(|(&chat_id, chat)| {
            let last = chat.last_message.as_ref().filter(|m| is_expired(m))?;
            Some((chat_id, last.id()))
        }));
        let mut outcome = UpdateOutcome::default();
        for (chat_id, ids) in by_chat(found) {
            self.forget_messages(chat_id, &ids, &mut outcome).await?;
        }
        Ok(outcome)
    }

    /// Removes messages from everything the engine keeps: the database, the open chat and its
    /// pins, the chat list; and names their files for the caller to remove.
    async fn hear_messages(
        &self,
        chat_id: i64,
        message_ids: &[i64],
        outcome: &mut UpdateOutcome,
    ) -> Result<(), DbError> {
        // A supergroup's may be in a topic, which is lost where a message is stored without it;
        // those are right again as soon as the history is loaded
        if chat_id > MAX_CHANNEL_CHAT_ID {
            let mut stored = self.db.load_messages_by_id(chat_id, message_ids).await?;
            stored.retain_mut(MessageEntry::hear);
            self.db.upsert_messages(chat_id, None, &stored).await?;
        }
        for &id in message_ids {
            let [is_shown, is_listed] = self.store.hear(chat_id, id);
            if is_shown {
                let changed = Notification::OpenChatMessageChanged(id);
                outcome.notifications.push(changed);
            }
            let chat = self.store.chats().get(&chat_id).cloned();
            if let Some(chat) = chat.filter(|_| is_listed) {
                self.db.upsert_chat(&chat, 0).await?;
                outcome.notifications.push(Notification::ChatListChanged);
            }
        }
        Ok(())
    }

    async fn forget_messages(
        &self,
        chat_id: i64,
        message_ids: &[i64],
        outcome: &mut UpdateOutcome,
    ) -> Result<(), DbError> {
        let mut gone = self.db.load_messages_by_id(chat_id, message_ids).await?;
        self.db.delete_messages(chat_id, message_ids).await?;

        if self.store.open_chat_id_i64() == chat_id {
            {
                let mut open = self.store.open_chat_messages();
                for &id in message_ids {
                    if let Some(message) = open.get_message(id)
                        && gone.iter().all(|m| m.id() != id)
                    {
                        gone.push(message);
                    }
                    open.remove_message(id);
                }
            }
            if let Some(&first) = message_ids.first() {
                outcome
                    .notifications
                    .push(Notification::OpenChatMessageChanged(first));
            }
            let mut pins = self.store.open_chat_pinned_snapshot();
            let before = pins.len();
            pins.retain(|pin| !message_ids.contains(&pin.id()));
            if pins.len() != before {
                self.store.set_open_chat_pinned(pins);
                outcome
                    .notifications
                    .push(Notification::OpenChatPinsChanged);
            }
        }

        let newest = self.db.load_messages(chat_id, None, 0, 1).await?.pop();
        let me = self.store.me();
        let updated = self.store.chats().get_mut(&chat_id).and_then(|chat| {
            let lost_last = chat
                .last_message
                .as_ref()
                .is_some_and(|m| message_ids.contains(&m.id()));
            let read_until = chat.last_read_inbox_message_id;
            let unread = gone
                .iter()
                .filter(|m| m.id() > read_until && m.sender_id() != me)
                .count();
            let unread = i32::try_from(unread)
                .unwrap_or(i32::MAX)
                .min(chat.unread_count);
            if lost_last {
                gone.extend(std::mem::replace(&mut chat.last_message, newest));
            }
            chat.unread_count -= unread;
            (lost_last || unread > 0).then(|| chat.clone())
        });
        if let Some(chat) = updated {
            self.db.upsert_chat(&chat, 0).await?;
            outcome.notifications.push(Notification::ChatListChanged);
            self.maybe_emit_unread_total(&mut outcome.notifications);
        }

        let mut files: BTreeSet<i32> = gone.iter().flat_map(own_files).collect();
        for message in self.store.open_chat_messages().ordered_messages() {
            for id in own_files(&message) {
                files.remove(&id);
            }
        }
        outcome.removed_files.extend(files);
        Ok(())
    }

    /// Applies one update to `Store` and `EngineDb`.
    pub async fn apply(&self, update: EngineUpdate) -> Result<UpdateOutcome, DbError> {
        let mut outcome = UpdateOutcome::default();
        let now_unix = 0i64;

        match update {
            EngineUpdate::User(user) => {
                if self.store.users().get(&user.id) == Some(&user) {
                    return Ok(outcome);
                }
                self.db.upsert_user(&user, now_unix).await?;
                let uid = user.id;
                self.store.users().insert(uid, user.clone());
                if self
                    .store
                    .open_chat_user()
                    .as_ref()
                    .is_some_and(|u| u.id == uid)
                {
                    self.store.set_open_chat_user(Some(user));
                }
                outcome.notifications.push(Notification::ChatListChanged);
            }
            EngineUpdate::UserStatus { user_id, status } => {
                let updated = {
                    let mut users = self.store.users();
                    users.get_mut(&user_id).map(|u| {
                        u.status = status;
                        u.clone()
                    })
                };
                if let Some(user) = updated {
                    self.db.upsert_user(&user, now_unix).await?;
                    if self
                        .store
                        .open_chat_user()
                        .as_ref()
                        .is_some_and(|u| u.id == user_id)
                    {
                        self.store.set_open_chat_user(Some(user));
                    }
                    outcome.notifications.push(Notification::ChatListChanged);
                }
            }
            EngineUpdate::Chat(chat) => {
                self.db.upsert_chat(&chat, now_unix).await?;
                self.store.upsert_chat(chat);
                outcome.notifications.push(Notification::ChatListChanged);
                self.maybe_emit_unread_total(&mut outcome.notifications);
            }
            EngineUpdate::ChatPositions { chat_id, positions } => {
                let updated = {
                    let mut chats = self.store.chats();
                    chats.get_mut(&chat_id).map(|chat| {
                        self.store.set_chat_positions(chat, positions);
                        chat.clone()
                    })
                };
                if let Some(chat) = updated {
                    self.db.upsert_chat(&chat, now_unix).await?;
                    outcome.notifications.push(Notification::ChatListChanged);
                    self.maybe_emit_unread_total(&mut outcome.notifications);
                }
            }
            EngineUpdate::ChatLastMessage {
                chat_id,
                last_message,
                positions,
            } => {
                let updated = {
                    let mut chats = self.store.chats();
                    chats.get_mut(&chat_id).map(|chat| {
                        chat.last_message = last_message;
                        if !positions.is_empty() {
                            self.store.set_chat_positions(chat, positions);
                        }
                        chat.clone()
                    })
                };
                if let Some(chat) = updated {
                    self.db.upsert_chat(&chat, now_unix).await?;
                    outcome.notifications.push(Notification::ChatListChanged);
                }
            }
            EngineUpdate::ChatReadInbox {
                chat_id,
                last_read_inbox_message_id,
                unread_count,
            } => {
                let updated = {
                    let mut chats = self.store.chats();
                    chats.get_mut(&chat_id).map(|chat| {
                        chat.last_read_inbox_message_id = last_read_inbox_message_id;
                        chat.unread_count = unread_count.max(0);
                        if unread_count == 0 {
                            chat.is_marked_as_unread = false;
                        }
                        chat.clone()
                    })
                };
                if let Some(chat) = updated {
                    self.db.upsert_chat(&chat, now_unix).await?;
                    outcome.notifications.push(Notification::ChatListChanged);
                    self.maybe_emit_unread_total(&mut outcome.notifications);
                }
            }
            EngineUpdate::ChatReadOutbox {
                chat_id,
                last_read_outbox_message_id,
            } => {
                let updated = {
                    let mut chats = self.store.chats();
                    chats.get_mut(&chat_id).map(|chat| {
                        chat.last_read_outbox_message_id = last_read_outbox_message_id;
                        chat.clone()
                    })
                };
                if let Some(chat) = updated {
                    self.db.upsert_chat(&chat, now_unix).await?;
                    outcome.notifications.push(Notification::ChatListChanged);
                }
            }
            EngineUpdate::ChatUnreadMentionCount {
                chat_id,
                unread_mention_count,
            } => {
                let updated = {
                    let mut chats = self.store.chats();
                    chats.get_mut(&chat_id).map(|chat| {
                        chat.unread_mention_count = unread_mention_count.max(0);
                        chat.clone()
                    })
                };
                if let Some(chat) = updated {
                    self.db.upsert_chat(&chat, now_unix).await?;
                    outcome.notifications.push(Notification::ChatListChanged);
                }
            }
            EngineUpdate::ChatMarkedAsUnread {
                chat_id,
                is_marked_as_unread,
            } => {
                let updated = {
                    let mut chats = self.store.chats();
                    chats.get_mut(&chat_id).map(|chat| {
                        chat.is_marked_as_unread = is_marked_as_unread;
                        chat.clone()
                    })
                };
                if let Some(chat) = updated {
                    self.db.upsert_chat(&chat, now_unix).await?;
                    outcome.notifications.push(Notification::ChatListChanged);
                }
            }
            EngineUpdate::ChatMuted { chat_id, is_muted } => {
                let updated = {
                    let mut chats = self.store.chats();
                    chats.get_mut(&chat_id).map(|chat| {
                        chat.is_muted = is_muted;
                        chat.clone()
                    })
                };
                if let Some(chat) = updated {
                    self.db.upsert_chat(&chat, now_unix).await?;
                    outcome.notifications.push(Notification::ChatListChanged);
                    self.maybe_emit_unread_total(&mut outcome.notifications);
                }
            }
            EngineUpdate::ChatPinned {
                chat_id,
                list,
                is_pinned,
            } => {
                let updated = {
                    let mut chats = self.store.chats();
                    let others = chats.values().filter(|chat| chat.id != chat_id);
                    let places = others.flat_map(|chat| &chat.positions);
                    let first = order::pinned_over(places.filter(|p| p.list == list));
                    chats.get_mut(&chat_id).map(|chat| {
                        let mut positions = chat.positions.clone();
                        let order = if is_pinned {
                            first
                        } else {
                            order::unpinned(chat)
                        };
                        if let Some(pos) = positions.iter_mut().find(|p| p.list == list) {
                            // One that is pinned already stays where it is among the others
                            if pos.is_pinned != is_pinned {
                                (pos.order, pos.is_pinned) = (order, is_pinned);
                            }
                        } else {
                            positions.push(ChatPosition {
                                list,
                                order,
                                is_pinned,
                            });
                        }
                        self.store.set_chat_positions(chat, positions);
                        chat.clone()
                    })
                };
                if let Some(chat) = updated {
                    self.db.upsert_chat(&chat, now_unix).await?;
                    outcome.notifications.push(Notification::ChatListChanged);
                }
            }
            EngineUpdate::PinnedChatsReordered { list, chat_ids } => {
                let mut changed = Vec::new();
                {
                    let mut chats = self.store.chats();
                    for (idx, &cid) in chat_ids.iter().enumerate() {
                        if let Some(chat) = chats.get_mut(&cid) {
                            let rank = order::pinned(chat_ids.len() - 1 - idx);
                            let mut positions = chat.positions.clone();
                            if let Some(pos) = positions.iter_mut().find(|p| p.list == list) {
                                pos.is_pinned = true;
                                pos.order = rank;
                            } else {
                                positions.push(ChatPosition {
                                    list,
                                    order: rank,
                                    is_pinned: true,
                                });
                            }
                            self.store.set_chat_positions(chat, positions);
                            changed.push(chat.clone());
                        }
                    }
                }
                for chat in changed {
                    self.db.upsert_chat(&chat, now_unix).await?;
                }
                outcome.notifications.push(Notification::ChatListChanged);
            }
            EngineUpdate::ChatFolderMoved { chat_id, list } => {
                let updated = {
                    let mut chats = self.store.chats();
                    chats.get_mut(&chat_id).map(|chat| {
                        let mut positions: Vec<ChatPosition> = chat
                            .positions
                            .iter()
                            .filter(|p| !matches!(p.list, TdChatList::Main | TdChatList::Archive))
                            .cloned()
                            .collect();
                        positions.push(ChatPosition {
                            list,
                            order: order::unpinned(chat),
                            is_pinned: false,
                        });
                        self.store.set_chat_positions(chat, positions);
                        chat.clone()
                    })
                };
                if let Some(chat) = updated {
                    self.db.upsert_chat(&chat, now_unix).await?;
                    outcome.notifications.push(Notification::ChatListChanged);
                    self.maybe_emit_unread_total(&mut outcome.notifications);
                }
            }
            EngineUpdate::ChatBlocked {
                chat_id,
                is_blocked,
            } => {
                let updated = {
                    let mut chats = self.store.chats();
                    chats.get_mut(&chat_id).map(|chat| {
                        chat.is_blocked = is_blocked;
                        chat.clone()
                    })
                };
                if let Some(chat) = updated {
                    self.db.upsert_chat(&chat, now_unix).await?;
                    outcome.notifications.push(Notification::ChatListChanged);
                }
            }
            EngineUpdate::ChatTitleChanged { chat_id, title } => {
                let updated = {
                    let mut chats = self.store.chats();
                    chats.get_mut(&chat_id).and_then(|chat| {
                        if chat.title == title || title.is_empty() {
                            return None;
                        }
                        chat.title = title;
                        Some(chat.clone())
                    })
                };
                if let Some(chat) = updated {
                    self.db.upsert_chat(&chat, now_unix).await?;
                    outcome.notifications.push(Notification::ChatListChanged);
                }
            }
            EngineUpdate::TopicPinned {
                chat_id,
                topic_id,
                is_pinned,
            } => {
                let mut topics = self.db.load_topics(chat_id).await?;
                if let Some(topic) = topics.iter_mut().find(|t| t.topic_id == topic_id) {
                    topic.is_pinned = is_pinned;
                    self.db.upsert_topic(topic).await?;
                }
                if self.store.open_chat_id_i64() == chat_id {
                    let mut open_topics = self.store.open_chat_topics_snapshot();
                    if let Some(topic) = open_topics.iter_mut().find(|t| t.topic_id == topic_id) {
                        topic.is_pinned = is_pinned;
                        self.store.set_open_chat_topics(open_topics);
                        outcome
                            .notifications
                            .push(Notification::OpenChatTopicsChanged);
                    }
                }
            }
            EngineUpdate::TopicReadInbox {
                chat_id,
                topic_id,
                last_read_inbox_message_id,
                unread_count,
            } => {
                let mut topics = self.db.load_topics(chat_id).await?;
                if let Some(topic) = topics.iter_mut().find(|t| t.topic_id == topic_id) {
                    topic.last_read_inbox_message_id = last_read_inbox_message_id;
                    topic.unread_count = unread_count.max(0);
                    self.db.upsert_topic(topic).await?;
                }
                if self.store.open_chat_id_i64() == chat_id {
                    let mut open_topics = self.store.open_chat_topics_snapshot();
                    if let Some(topic) = open_topics.iter_mut().find(|t| t.topic_id == topic_id) {
                        topic.last_read_inbox_message_id = last_read_inbox_message_id;
                        topic.unread_count = unread_count.max(0);
                        self.store.set_open_chat_topics(open_topics);
                        outcome
                            .notifications
                            .push(Notification::OpenChatTopicsChanged);
                    }
                }
            }
            EngineUpdate::TopicMuted {
                chat_id,
                topic_id,
                is_muted,
            } => {
                let mut topics = self.db.load_topics(chat_id).await?;
                if let Some(topic) = topics.iter_mut().find(|t| t.topic_id == topic_id) {
                    topic.is_muted = is_muted;
                    self.db.upsert_topic(topic).await?;
                }
                if self.store.open_chat_id_i64() == chat_id {
                    let mut open_topics = self.store.open_chat_topics_snapshot();
                    if let Some(topic) = open_topics.iter_mut().find(|t| t.topic_id == topic_id) {
                        topic.is_muted = is_muted;
                        self.store.set_open_chat_topics(open_topics);
                        outcome
                            .notifications
                            .push(Notification::OpenChatTopicsChanged);
                    }
                }
            }
            EngineUpdate::ChatDraft {
                chat_id,
                topic_id,
                draft,
            } => {
                if let Some(tid) = topic_id {
                    let mut topics = self.db.load_topics(chat_id).await?;
                    if let Some(topic) = topics.iter_mut().find(|t| t.topic_id == tid) {
                        topic.draft = draft.clone();
                        self.db.upsert_topic(topic).await?;
                    }
                    if self.store.open_chat_id_i64() == chat_id {
                        let mut open_topics = self.store.open_chat_topics_snapshot();
                        if let Some(topic) = open_topics.iter_mut().find(|t| t.topic_id == tid) {
                            topic.draft = draft;
                            self.store.set_open_chat_topics(open_topics);
                            outcome
                                .notifications
                                .push(Notification::OpenChatTopicsChanged);
                        }
                    }
                } else {
                    let updated = {
                        let mut chats = self.store.chats();
                        chats.get_mut(&chat_id).map(|chat| {
                            chat.draft = draft;
                            chat.clone()
                        })
                    };
                    if let Some(chat) = updated {
                        self.db.upsert_chat(&chat, now_unix).await?;
                        outcome.notifications.push(Notification::ChatListChanged);
                    }
                }
            }
            EngineUpdate::NewMessage {
                chat_id,
                topic,
                message,
                pts,
                pts_count,
                silent,
                chat_order,
            } => {
                let topic_id = topic.map(MessageTopicRef::forum_topic_id);
                let (already_applied, gap_detected) = self
                    .advance_pts(
                        chat_id,
                        topic_id.unwrap_or(0),
                        pts,
                        pts_count,
                        Some(message.id()),
                    )
                    .await?;
                outcome.gap_detected = gap_detected;
                if already_applied {
                    return Ok(outcome);
                }

                let me = self.store.me();
                let is_incoming = message.sender_id() != me;
                let msg_id = message.id();
                let next_order = chat_order.unwrap_or_else(|| order::by_message(&message));
                // The chat list, or a request of ours, may have brought it before
                let is_known = !self
                    .db
                    .load_messages_by_id(chat_id, &[msg_id])
                    .await?
                    .is_empty();
                self.db
                    .upsert_messages(chat_id, topic_id, std::slice::from_ref(&message))
                    .await?;

                let (updated_chat, is_quiet) = {
                    let mut chats = self.store.chats();
                    if let Some(chat) = chats.get_mut(&chat_id) {
                        let is_unread = msg_id > chat.last_read_inbox_message_id;
                        let is_newest = chat.last_message.as_ref().is_none_or(|m| m.id() < msg_id);
                        if is_newest {
                            chat.last_message = Some(message.clone());
                            if is_incoming && is_unread {
                                chat.unread_count += 1;
                            }
                        }
                        let mut positions = chat.positions.clone();
                        if let Some(pos) = positions
                            .iter_mut()
                            .find(|p| p.list == TdChatList::Main || p.list == TdChatList::Archive)
                        {
                            if !pos.is_pinned && next_order > pos.order {
                                pos.order = next_order;
                            }
                        } else {
                            positions.push(ChatPosition {
                                list: TdChatList::Main,
                                order: next_order,
                                is_pinned: false,
                            });
                        }
                        self.store.set_chat_positions(chat, positions);
                        (Some(chat.clone()), chat.is_muted || !is_unread)
                    } else {
                        (None, false)
                    }
                };
                if let Some(chat) = updated_chat {
                    self.db.upsert_chat(&chat, now_unix).await?;
                }

                if self.store.open_chat_id_i64() == chat_id {
                    if self.store.shows_message_topic(topic) {
                        let mut open = self.store.open_chat_messages();
                        // A message of ours: from the request that sent it, and as an update
                        let is_shown = open.get_message(msg_id).is_some();
                        open.insert_messages(std::iter::once(message.clone()));
                        outcome.notifications.push(if is_shown {
                            Notification::OpenChatMessageChanged(msg_id)
                        } else {
                            Notification::OpenChatMessageAdded(msg_id)
                        });
                    }
                    if self.store.open_chat_is_forum()
                        && self.store.add_open_chat_topic_message(topic, &message)
                    {
                        outcome
                            .notifications
                            .push(Notification::OpenChatTopicsChanged);
                    }
                }

                if is_incoming && !is_quiet && !is_known {
                    let alert = self.store.message_alert(chat_id, &message, true, silent);
                    outcome.notifications.push(Notification::NewMessage(alert));
                }
                outcome.notifications.push(Notification::ChatListChanged);
                self.maybe_emit_unread_total(&mut outcome.notifications);
            }
            EngineUpdate::MessageEdited {
                chat_id,
                message,
                pts,
                pts_count,
            } => {
                let (already_applied, gap_detected) = self
                    .advance_pts(chat_id, 0, pts, pts_count, Some(message.id()))
                    .await?;
                outcome.gap_detected = gap_detected;
                if already_applied {
                    return Ok(outcome);
                }

                self.db
                    .upsert_messages(chat_id, None, std::slice::from_ref(&message))
                    .await?;
                if self.store.open_chat_id_i64() == chat_id {
                    self.store
                        .open_chat_messages()
                        .insert_messages(std::iter::once(message.clone()));
                    outcome
                        .notifications
                        .push(Notification::OpenChatMessageChanged(message.id()));
                }
                let updated_chat = {
                    let mut chats = self.store.chats();
                    chats.get_mut(&chat_id).and_then(|chat| {
                        if chat
                            .last_message
                            .as_ref()
                            .is_some_and(|m| m.id() == message.id())
                        {
                            chat.last_message = Some(message);
                            Some(chat.clone())
                        } else {
                            None
                        }
                    })
                };
                if let Some(chat) = updated_chat {
                    self.db.upsert_chat(&chat, now_unix).await?;
                    outcome.notifications.push(Notification::ChatListChanged);
                }
            }
            EngineUpdate::MessagesDeleted {
                chat_id,
                message_ids,
                pts,
                pts_count,
            } => {
                let (already_applied, gap_detected) =
                    self.advance_pts(chat_id, 0, pts, pts_count, None).await?;
                outcome.gap_detected = gap_detected;
                if already_applied {
                    return Ok(outcome);
                }

                self.forget_messages(chat_id, &message_ids, &mut outcome)
                    .await?;
            }
            EngineUpdate::AccountMessagesDeleted { message_ids } => {
                for (chat_id, ids) in self.chats_of(&message_ids).await? {
                    self.forget_messages(chat_id, &ids, &mut outcome).await?;
                }
            }
            EngineUpdate::MessagesHeard {
                chat_id,
                message_ids,
            } => {
                let by_chat = match chat_id {
                    Some(chat_id) => BTreeMap::from([(chat_id, message_ids)]),
                    None => self.chats_of(&message_ids).await?,
                };
                for (chat_id, ids) in by_chat {
                    self.hear_messages(chat_id, &ids, &mut outcome).await?;
                }
            }
            EngineUpdate::MessagePinned {
                chat_id,
                message_id,
                is_pinned,
            } => {
                if self.store.open_chat_id_i64() == chat_id {
                    if let Some(msg) = self.store.open_chat_messages().get_message_mut(message_id) {
                        msg.set_is_pinned(is_pinned);
                    }
                    let mut pins = self.store.open_chat_pinned_snapshot();
                    if is_pinned {
                        if !pins.iter().any(|p| p.id() == message_id)
                            && let Some(msg) = self.store.get_message(message_id)
                        {
                            pins.insert(0, msg);
                        }
                    } else {
                        pins.retain(|p| p.id() != message_id);
                    }
                    self.store.set_open_chat_pinned(pins);
                    outcome
                        .notifications
                        .push(Notification::OpenChatPinsChanged);
                }
            }
            EngineUpdate::MessageReactions {
                chat_id,
                message_id,
                reactions,
            } => {
                if self.store.open_chat_id_i64() == chat_id
                    && let Some(msg) = self.store.open_chat_messages().get_message_mut(message_id)
                {
                    msg.set_reactions(reactions);
                    outcome
                        .notifications
                        .push(Notification::OpenChatMessageChanged(message_id));
                }
            }
            EngineUpdate::TopicInfo(info) => {
                if self.store.set_open_chat_topic_info(&info) {
                    outcome
                        .notifications
                        .push(Notification::OpenChatTopicsChanged);
                }
            }
            EngineUpdate::TopicState(update) => {
                if self.store.update_open_chat_topic(&update) {
                    outcome
                        .notifications
                        .push(Notification::OpenChatTopicsChanged);
                }
            }
            EngineUpdate::ChatActivity {
                chat_id,
                sender,
                topic,
                kind,
            } => {
                if self
                    .store
                    .set_chat_activity(chat_id, sender, topic, kind, Instant::now())
                {
                    outcome
                        .notifications
                        .push(Notification::OpenChatActivityChanged);
                }
            }
            EngineUpdate::NewSignIn(alert) => {
                outcome.notifications.push(Notification::NewSignIn(alert));
            }
        }

        Ok(outcome)
    }

    fn maybe_emit_unread_total(&self, notifications: &mut Vec<Notification>) {
        let total: i32 = self
            .store
            .chat_list()
            .into_iter()
            .filter(|c| !c.is_muted)
            .map(|c| c.unread_count)
            .sum();
        let mut last = self.last_unread_total.lock().unwrap();
        if *last != Some(total) {
            *last = Some(total);
            notifications.push(Notification::UnreadCountChanged(total));
        }
    }
}
