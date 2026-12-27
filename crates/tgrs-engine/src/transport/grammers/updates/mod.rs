//! Telegram's updates as [`EngineUpdate`]s. `grammers` puts them in order, asks for what is
//! missing after a gap or a lost connection, and continues where the last run stopped.

use std::sync::Arc;

use grammers_mtsender::{SenderPoolHandle, UpdatesConfiguration, UpdatesReceiver};
use grammers_session::storages::ErasedSession;
use grammers_session::types::UpdateState as SessionUpdateState;
use grammers_session::updates::UpdatesLike;
use grammers_tl_types as tl;
use tgrs_core::model::{ActivityKind, ClientError, MessageTopicRef, SignInAlert, TdMessageSender};
use tokio::sync::mpsc;

use super::{
    GrammersTransport, channel_to_bot_api_id, is_muted, map_invocation_error, message_from_tl,
    peer_to_chat_id, reactions_from_tl, user_from_tl, user_status_from_tl,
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

    fn convert(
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
        let updates = updates.into_iter().flat_map(|u| self.convert_one(u));
        users.chain(updates).collect()
    }

    fn convert_one(&self, update: tl::enums::Update) -> Vec<EngineUpdate> {
        use tl::enums::Update;
        let one = match update {
            Update::NewMessage(u) => self.new_message(&u.message),
            Update::NewChannelMessage(u) => self.new_message(&u.message),
            Update::EditMessage(u) => self.edited_message(&u.message),
            Update::EditChannelMessage(u) => self.edited_message(&u.message),
            Update::DeleteMessages(u) if !u.messages.is_empty() => {
                Some(EngineUpdate::AccountMessagesDeleted {
                    message_ids: u.messages.into_iter().map(i64::from).collect(),
                })
            }
            Update::DeleteChannelMessages(u) if !u.messages.is_empty() => {
                Some(EngineUpdate::MessagesDeleted {
                    chat_id: channel_to_bot_api_id(u.channel_id),
                    message_ids: u.messages.into_iter().map(i64::from).collect(),
                    pts: None,
                    pts_count: 0,
                })
            }
            // Those with a topic tell about the topic alone
            Update::ReadHistoryInbox(u) if u.top_msg_id.is_none() => {
                Some(EngineUpdate::ChatReadInbox {
                    chat_id: peer_to_chat_id(&u.peer),
                    last_read_inbox_message_id: i64::from(u.max_id),
                    unread_count: u.still_unread_count,
                })
            }
            Update::ReadChannelInbox(u) => Some(EngineUpdate::ChatReadInbox {
                chat_id: channel_to_bot_api_id(u.channel_id),
                last_read_inbox_message_id: i64::from(u.max_id),
                unread_count: u.still_unread_count,
            }),
            Update::ReadHistoryOutbox(u) => Some(EngineUpdate::ChatReadOutbox {
                chat_id: peer_to_chat_id(&u.peer),
                last_read_outbox_message_id: i64::from(u.max_id),
            }),
            Update::ReadChannelOutbox(u) => Some(EngineUpdate::ChatReadOutbox {
                chat_id: channel_to_bot_api_id(u.channel_id),
                last_read_outbox_message_id: i64::from(u.max_id),
            }),
            Update::DialogUnreadMark(u) => match &u.peer {
                tl::enums::DialogPeer::Peer(p) if u.saved_peer_id.is_none() => {
                    Some(EngineUpdate::ChatMarkedAsUnread {
                        chat_id: peer_to_chat_id(&p.peer),
                        is_marked_as_unread: u.unread,
                    })
                }
                _ => None,
            },
            Update::NotifySettings(u) => match &u.peer {
                tl::enums::NotifyPeer::Peer(p) => {
                    let tl::enums::PeerNotifySettings::Settings(settings) = &u.notify_settings;
                    Some(EngineUpdate::ChatMuted {
                        chat_id: peer_to_chat_id(&p.peer),
                        is_muted: is_muted(settings),
                    })
                }
                _ => None,
            },
            Update::UserStatus(u) => Some(EngineUpdate::UserStatus {
                user_id: u.user_id,
                status: user_status_from_tl(Some(&u.status)),
            }),
            Update::UserTyping(u) => Some(EngineUpdate::ChatActivity {
                chat_id: u.user_id,
                sender: TdMessageSender::User(u.user_id),
                topic: u.top_msg_id.map(MessageTopicRef::Forum),
                kind: activity_from_tl(&u.action),
            }),
            Update::ChatUserTyping(u) => Some(EngineUpdate::ChatActivity {
                chat_id: -u.chat_id,
                sender: sender_from_tl(&u.from_id),
                topic: None,
                kind: activity_from_tl(&u.action),
            }),
            Update::ChannelUserTyping(u) => Some(EngineUpdate::ChatActivity {
                chat_id: channel_to_bot_api_id(u.channel_id),
                sender: sender_from_tl(&u.from_id),
                topic: u.top_msg_id.map(MessageTopicRef::Forum),
                kind: activity_from_tl(&u.action),
            }),
            Update::MessageReactions(u) => {
                let tl::enums::MessageReactions::Reactions(reactions) = &u.reactions;
                // `min` ones don't say which are the user's own
                (!reactions.min).then(|| EngineUpdate::MessageReactions {
                    chat_id: peer_to_chat_id(&u.peer),
                    message_id: i64::from(u.msg_id),
                    reactions: reactions_from_tl(&u.reactions),
                })
            }
            Update::PinnedMessages(u) => {
                return pins(peer_to_chat_id(&u.peer), u.pinned, &u.messages);
            }
            Update::PinnedChannelMessages(u) => {
                return pins(channel_to_bot_api_id(u.channel_id), u.pinned, &u.messages);
            }
            Update::NewAuthorization(u) if u.unconfirmed => {
                Some(EngineUpdate::NewSignIn(SignInAlert {
                    device_model: u.device.unwrap_or_default(),
                    location: u.location.unwrap_or_default(),
                }))
            }
            _ => None,
        };
        one.into_iter().collect()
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

fn sender_from_tl(peer: &tl::enums::Peer) -> TdMessageSender {
    match peer {
        tl::enums::Peer::User(user) => TdMessageSender::User(user.user_id),
        _ => TdMessageSender::Chat(peer_to_chat_id(peer)),
    }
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
