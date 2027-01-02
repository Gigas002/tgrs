//! Telegram's updates as [`EngineUpdate`]s. `grammers` puts them in order, asks for what is
//! missing after a gap or a lost connection, and continues where the last run stopped.

use std::sync::Arc;

use grammers_client::update::desktop::{DesktopUpdate, DialogTarget, NotifyTarget};
use grammers_mtsender::{SenderPoolHandle, UpdatesConfiguration, UpdatesReceiver};
use grammers_session::storages::ErasedSession;
use grammers_session::types::{PeerId, PeerKind, UpdateState as SessionUpdateState};
use grammers_session::updates::UpdatesLike;
use grammers_tl_types as tl;
use tgrs_core::model::{
    ActivityKind, ClientError, MessageTopicRef, SignInAlert, TdChatList, TdMessageSender,
};
use tokio::sync::mpsc;

use super::{
    GrammersTransport, channel_to_bot_api_id, chosen_reactions_from_tl, is_muted,
    map_invocation_error, message_from_tl, reactions_from_tl, user_from_tl, user_status_from_tl,
};
use crate::updates::EngineUpdate;

#[cfg(test)]
mod tests;

/// What a new connection pool receives, until [`GrammersTransport::next_batch`] takes it.
pub(super) struct Incoming {
    pub(super) handle: SenderPoolHandle,
    pub(super) session: Arc<ErasedSession>,
    pub(super) updates: mpsc::Receiver<UpdatesLike>,
}

fn session_error(err: Box<dyn std::error::Error + Send + Sync>) -> ClientError {
    ClientError::new(500, err.to_string())
}

fn peer_id_to_chat_id(peer: PeerId) -> Option<i64> {
    let bare = peer.bare_id()?;
    Some(match peer.kind() {
        PeerKind::User => bare,
        PeerKind::Chat => -bare,
        PeerKind::Channel => channel_to_bot_api_id(bare),
    })
}

fn folder_id_to_list(folder_id: Option<i32>) -> TdChatList {
    match folder_id {
        Some(1) => TdChatList::Archive,
        Some(0) | None => TdChatList::Main,
        Some(id) => TdChatList::Folder(id),
    }
}

impl GrammersTransport {
    /// Waits for the next updates. Safe to cancel: what wasn't returned comes again.
    pub(super) async fn next_batch(&self) -> Result<Vec<EngineUpdate>, ClientError> {
        let client = self.ensure_client().await?;
        let mut receiver = self.receiver.lock().await;
        if self.incoming.lock().unwrap().is_some() {
            if !self.session.restore_updates_state().await? {
                // The first run: only what comes from now on is new
                let request = tl::functions::updates::GetState {};
                let tl::enums::updates::State::State(state) = client
                    .invoke(&request)
                    .await
                    .map_err(map_invocation_error)?;
                self.start_updates_at(&state).await?;
            }
            let incoming = self.incoming.lock().unwrap().take();
            if let Some(incoming) = incoming {
                let configuration = UpdatesConfiguration { catch_up: true };
                *receiver = Some(
                    UpdatesReceiver::create(
                        incoming.handle,
                        incoming.session,
                        incoming.updates,
                        configuration,
                    )
                    .await
                    .map_err(session_error)?,
                );
            }
        }
        let Some(receiver) = receiver.as_mut() else {
            return Err(ClientError::new(503, "no connection to receive updates"));
        };
        let (updates, users, chats) = receiver.next().await.map_err(map_invocation_error)?;
        let updates = updates.into_iter().map(|(update, _)| update).collect();
        Ok(self.convert(updates, &users, &chats))
    }

    /// Remembers that everything returned so far was applied: the next run continues after it.
    pub(super) async fn confirm_batch(&self) -> Result<(), ClientError> {
        match self.receiver.lock().await.as_ref() {
            Some(receiver) => receiver.sync_update_state().await.map_err(session_error),
            None => Ok(()),
        }
    }

    pub(super) async fn start_updates_at(
        &self,
        state: &tl::types::updates::State,
    ) -> Result<(), ClientError> {
        use grammers_session::Session;
        let state = grammers_session::types::UpdatesState {
            pts: state.pts,
            qts: state.qts,
            date: state.date,
            seq: state.seq,
            channels: Vec::new(),
        };
        self.session
            .set_update_state(SessionUpdateState::All(state))
            .await
            .map_err(|err| ClientError::new(500, err.to_string()))
    }

    pub(super) fn convert(
        &self,
        updates: Vec<tl::enums::Update>,
        users: &[tl::enums::User],
        chats: &[tl::enums::Chat],
    ) -> Vec<EngineUpdate> {
        self.remember_users(users);
        self.remember_chats(chats);
        let users = users.iter().filter_map(|user| match user {
            // A `min` user lacks what we may already know, as the phone number
            tl::enums::User::User(user) if !user.min => {
                Some(EngineUpdate::User(user_from_tl(user)))
            }
            _ => None,
        });
        let chat_titles = chats.iter().filter_map(|chat| match chat {
            tl::enums::Chat::Chat(g) if !g.title.is_empty() => {
                Some(EngineUpdate::ChatTitleChanged {
                    chat_id: -g.id,
                    title: g.title.clone(),
                })
            }
            tl::enums::Chat::Channel(ch) if !ch.min && !ch.title.is_empty() => {
                Some(EngineUpdate::ChatTitleChanged {
                    chat_id: channel_to_bot_api_id(ch.id),
                    title: ch.title.clone(),
                })
            }
            _ => None,
        });
        let updates = updates.into_iter().flat_map(|u| self.convert_one(u));
        users.chain(chat_titles).chain(updates).collect()
    }

    fn convert_one(&self, update: tl::enums::Update) -> Vec<EngineUpdate> {
        use tl::enums::Update;
        // Handle message-level updates directly; delegate desktop state-sync updates to
        // `grammers`'s typed `DesktopUpdate` decoder so all 16 desktop families stay in sync.
        match &update {
            Update::NewMessage(u) => return self.new_message(&u.message).into_iter().collect(),
            Update::NewChannelMessage(u) => {
                return self.new_message(&u.message).into_iter().collect();
            }
            Update::EditMessage(u) => {
                return self.edited_message(&u.message).into_iter().collect();
            }
            Update::EditChannelMessage(u) => {
                return self.edited_message(&u.message).into_iter().collect();
            }
            Update::DeleteMessages(u) if !u.messages.is_empty() => {
                return vec![EngineUpdate::AccountMessagesDeleted {
                    message_ids: u.messages.iter().copied().map(i64::from).collect(),
                }];
            }
            Update::DeleteChannelMessages(u) if !u.messages.is_empty() => {
                return vec![EngineUpdate::MessagesDeleted {
                    chat_id: channel_to_bot_api_id(u.channel_id),
                    message_ids: u.messages.iter().copied().map(i64::from).collect(),
                    pts: None,
                    pts_count: 0,
                }];
            }
            Update::ReadMessagesContents(u) => {
                return vec![EngineUpdate::MessagesHeard {
                    chat_id: None,
                    message_ids: u.messages.iter().copied().map(i64::from).collect(),
                }];
            }
            Update::ChannelReadMessagesContents(u) => {
                return vec![EngineUpdate::MessagesHeard {
                    chat_id: Some(channel_to_bot_api_id(u.channel_id)),
                    message_ids: u.messages.iter().copied().map(i64::from).collect(),
                }];
            }
            Update::DialogUnreadMark(u) if u.saved_peer_id.is_some() => return Vec::new(),
            _ => {}
        }

        let Some(desktop) = DesktopUpdate::from_raw(&update) else {
            return Vec::new();
        };

        match desktop {
            DesktopUpdate::DraftMessage {
                peer,
                top_msg_id,
                text,
                ..
            } => peer_id_to_chat_id(peer)
                .map(|chat_id| EngineUpdate::ChatDraft {
                    chat_id,
                    topic_id: top_msg_id,
                    draft: text.unwrap_or_default(),
                })
                .into_iter()
                .collect(),
            DesktopUpdate::DialogPinned {
                target: DialogTarget::Peer(peer),
                folder_id,
                pinned,
            } => peer_id_to_chat_id(peer)
                .map(|chat_id| EngineUpdate::ChatPinned {
                    chat_id,
                    list: folder_id_to_list(folder_id),
                    is_pinned: pinned,
                })
                .into_iter()
                .collect(),
            DesktopUpdate::PinnedDialogs {
                folder_id,
                order: Some(targets),
            } => {
                let chat_ids: Vec<i64> = targets
                    .into_iter()
                    .filter_map(|t| match t {
                        DialogTarget::Peer(p) => peer_id_to_chat_id(p),
                        _ => None,
                    })
                    .collect();
                if chat_ids.is_empty() {
                    Vec::new()
                } else {
                    vec![EngineUpdate::PinnedChatsReordered {
                        list: folder_id_to_list(folder_id),
                        chat_ids,
                    }]
                }
            }
            DesktopUpdate::FolderPeers { peers } => peers
                .into_iter()
                .filter_map(|(peer, folder_id)| {
                    peer_id_to_chat_id(peer).map(|chat_id| EngineUpdate::ChatFolderMoved {
                        chat_id,
                        list: folder_id_to_list(Some(folder_id)),
                    })
                })
                .collect(),
            DesktopUpdate::ReadHistoryInbox {
                peer,
                max_id,
                still_unread_count,
                top_msg_id,
                ..
            } => {
                let Some(chat_id) = peer_id_to_chat_id(peer) else {
                    return Vec::new();
                };
                if let Some(topic_id) = top_msg_id {
                    vec![EngineUpdate::TopicReadInbox {
                        chat_id,
                        topic_id,
                        last_read_inbox_message_id: i64::from(max_id),
                        unread_count: still_unread_count,
                    }]
                } else {
                    vec![EngineUpdate::ChatReadInbox {
                        chat_id,
                        last_read_inbox_message_id: i64::from(max_id),
                        unread_count: still_unread_count,
                    }]
                }
            }
            DesktopUpdate::ReadHistoryOutbox { peer, max_id } => peer_id_to_chat_id(peer)
                .map(|chat_id| EngineUpdate::ChatReadOutbox {
                    chat_id,
                    last_read_outbox_message_id: i64::from(max_id),
                })
                .into_iter()
                .collect(),
            DesktopUpdate::DialogUnreadMark {
                target: DialogTarget::Peer(peer),
                unread,
            } => peer_id_to_chat_id(peer)
                .map(|chat_id| EngineUpdate::ChatMarkedAsUnread {
                    chat_id,
                    is_marked_as_unread: unread,
                })
                .into_iter()
                .collect(),
            DesktopUpdate::NotifySettings {
                target,
                mute_until,
                silent,
                ..
            } => {
                let dummy = tl::types::PeerNotifySettings {
                    show_previews: None,
                    silent,
                    mute_until,
                    ios_sound: None,
                    android_sound: None,
                    other_sound: None,
                    stories_muted: None,
                    stories_hide_sender: None,
                    stories_ios_sound: None,
                    stories_android_sound: None,
                    stories_other_sound: None,
                };
                let muted = is_muted(&dummy);
                match target {
                    NotifyTarget::Peer(peer) => peer_id_to_chat_id(peer)
                        .map(|chat_id| EngineUpdate::ChatMuted {
                            chat_id,
                            is_muted: muted,
                        })
                        .into_iter()
                        .collect(),
                    NotifyTarget::ForumTopic { peer, top_msg_id } => peer_id_to_chat_id(peer)
                        .map(|chat_id| EngineUpdate::TopicMuted {
                            chat_id,
                            topic_id: top_msg_id,
                            is_muted: muted,
                        })
                        .into_iter()
                        .collect(),
                    _ => Vec::new(),
                }
            }
            DesktopUpdate::PeerBlocked {
                peer,
                blocked,
                blocked_my_stories_from,
            } if !blocked_my_stories_from => peer_id_to_chat_id(peer)
                .map(|chat_id| EngineUpdate::ChatBlocked {
                    chat_id,
                    is_blocked: blocked,
                })
                .into_iter()
                .collect(),
            DesktopUpdate::UserStatus { user_id, status } => vec![EngineUpdate::UserStatus {
                user_id,
                status: user_status_from_tl(Some(&status)),
            }],
            DesktopUpdate::UserTyping {
                peer,
                from,
                top_msg_id,
                action,
            } => {
                let Some(chat_id) = peer_id_to_chat_id(peer) else {
                    return Vec::new();
                };
                let sender = match from.kind() {
                    PeerKind::User => TdMessageSender::User(from.bare_id().unwrap_or(0)),
                    _ => TdMessageSender::Chat(peer_id_to_chat_id(from).unwrap_or(chat_id)),
                };
                vec![EngineUpdate::ChatActivity {
                    chat_id,
                    sender,
                    topic: top_msg_id.map(MessageTopicRef::Forum),
                    kind: activity_from_tl(&action),
                }]
            }
            DesktopUpdate::MessageReactions {
                peer,
                msg_id,
                reactions,
                ..
            } => {
                if reactions.min {
                    return Vec::new();
                }
                let Some(chat_id) = peer_id_to_chat_id(peer) else {
                    return Vec::new();
                };
                let wrapped = tl::enums::MessageReactions::Reactions(reactions);
                self.peers.lock().unwrap().chosen_reactions.insert(
                    (chat_id, i64::from(msg_id)),
                    chosen_reactions_from_tl(&wrapped),
                );
                vec![EngineUpdate::MessageReactions {
                    chat_id,
                    message_id: i64::from(msg_id),
                    reactions: reactions_from_tl(&wrapped),
                }]
            }
            DesktopUpdate::PinnedMessages {
                peer,
                pinned,
                messages,
            } => peer_id_to_chat_id(peer)
                .map(|chat_id| pins(chat_id, pinned, &messages))
                .unwrap_or_default(),
            DesktopUpdate::NewAuthorization {
                unconfirmed: true,
                device,
                location,
                ..
            } => vec![EngineUpdate::NewSignIn(SignInAlert {
                device_model: device.unwrap_or_default(),
                location: location.unwrap_or_default(),
            })],
            DesktopUpdate::PinnedForumTopic {
                peer,
                topic_id,
                pinned,
            } => peer_id_to_chat_id(peer)
                .map(|chat_id| EngineUpdate::TopicPinned {
                    chat_id,
                    topic_id,
                    is_pinned: pinned,
                })
                .into_iter()
                .collect(),
            _ => Vec::new(),
        }
    }

    fn new_message(&self, message: &tl::enums::Message) -> Option<EngineUpdate> {
        let (chat_id, entry) = message_from_tl(message, None, Some(self))?;
        let (silent, reply_to) = match message {
            tl::enums::Message::Message(m) => (m.silent, m.reply_to.as_ref()),
            tl::enums::Message::Service(m) => (m.silent, m.reply_to.as_ref()),
            tl::enums::Message::Empty(_) => return None,
        };
        Some(EngineUpdate::NewMessage {
            chat_id,
            topic: reply_to.and_then(topic_from_tl),
            message: entry,
            // `grammers` has put it in order
            pts: None,
            pts_count: 0,
            silent,
            chat_order: None,
        })
    }

    fn edited_message(&self, message: &tl::enums::Message) -> Option<EngineUpdate> {
        let (chat_id, message) = message_from_tl(message, None, Some(self))?;
        Some(EngineUpdate::MessageEdited {
            chat_id,
            message,
            pts: None,
            pts_count: 0,
        })
    }
}

fn pins(chat_id: i64, is_pinned: bool, message_ids: &[i32]) -> Vec<EngineUpdate> {
    message_ids
        .iter()
        .map(|&id| EngineUpdate::MessagePinned {
            chat_id,
            message_id: i64::from(id),
            is_pinned,
        })
        .collect()
}

/// The forum topic of a message, from what it replies to: a topic is a reply to its first message.
fn topic_from_tl(reply_to: &tl::enums::MessageReplyHeader) -> Option<MessageTopicRef> {
    let tl::enums::MessageReplyHeader::Header(header) = reply_to else {
        return None;
    };
    let first = header.reply_to_top_id.or(header.reply_to_msg_id);
    first
        .filter(|_| header.forum_topic)
        .map(MessageTopicRef::Forum)
}

fn activity_from_tl(action: &tl::enums::SendMessageAction) -> Option<ActivityKind> {
    use tl::enums::SendMessageAction as Action;
    Some(match action {
        Action::SendMessageCancelAction => return None,
        Action::SendMessageTypingAction => ActivityKind::Typing,
        Action::SendMessageRecordAudioAction => ActivityKind::RecordingVoice,
        Action::SendMessageRecordVideoAction | Action::SendMessageRecordRoundAction => {
            ActivityKind::RecordingVideo
        }
        Action::SendMessageUploadVideoAction(_)
        | Action::SendMessageUploadAudioAction(_)
        | Action::SendMessageUploadPhotoAction(_)
        | Action::SendMessageUploadDocumentAction(_)
        | Action::SendMessageUploadRoundAction(_) => ActivityKind::SendingFile,
        Action::SendMessageChooseStickerAction => ActivityKind::ChoosingSticker,
        _ => ActivityKind::Other,
    })
}
