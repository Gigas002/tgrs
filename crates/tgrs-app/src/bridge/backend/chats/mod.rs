//! Acting on chats: muting, archiving, pinning, leaving, finding, profiles.

use std::sync::atomic::Ordering;
use tgrs_i18n::t;

use tgrs_core::model::{ChatCommand, PinMoveError, TdChatList, move_pinned};

use super::Backend;
use crate::bridge::types::{BackendCommand, BackendEvent};

#[cfg(test)]
mod tests;

/// Chats loaded at once when the list's end comes near.
const MORE_CHATS: i32 = 50;
/// Results per page of shared media.
const SHARED_MEDIA_PAGE: i32 = 50;

/// What to tell when TDLib can't find the chat of `@username`.
pub(super) fn find_failure(username: &str, error: &str) -> String {
    if error.contains("NOT_OCCUPIED") || error.contains("not found") {
        t!("chats-username-unknown", username = username)
    } else if error.contains("INVALID") {
        t!("chats-username-invalid", username = username)
    } else {
        t!("chats-username-failed", username = username, error = error)
    }
}

/// Why a pinned chat can't move further.
pub(super) fn pin_move_failure(error: PinMoveError, up: bool) -> &'static str {
    match error {
        PinMoveError::NotPinned => t!("chats-move-not-pinned"),
        PinMoveError::AtEdge if up => t!("chats-move-first"),
        PinMoveError::AtEdge => t!("chats-move-last"),
    }
}

impl Backend {
    pub(super) async fn run_chat(&self, command: BackendCommand) {
        let requests = &self.requests;
        match command {
            BackendCommand::Chat { command, chat_id } => self.chat_command(command, chat_id).await,
            BackendCommand::LoadMoreChats(archived) => {
                let all_loaded = &self.all_chats[usize::from(archived)];
                if !all_loaded.load(Ordering::Relaxed) {
                    let list = if archived {
                        TdChatList::Archive
                    } else {
                        TdChatList::Main
                    };
                    let more = requests.load_chats(list, MORE_CHATS).await;
                    all_loaded.store(!more, Ordering::Relaxed);
                }
            }
            BackendCommand::LoadAlbum {
                chat_id,
                message_id,
            } => {
                /// As many messages as an album can have, and the one after the last.
                const AROUND: i32 = 11;
                let (messages, _) = requests
                    .get_chat_history_batch(chat_id, None, message_id, -1, AROUND)
                    .await;
                self.emit(BackendEvent::AlbumLoaded { chat_id, messages });
            }
            BackendCommand::MovePinnedChat { chat_id, up } => {
                let archived = self.store.is_archived(chat_id);
                match move_pinned(&self.store.pinned_chat_ids(archived), chat_id, up) {
                    Ok(order) => {
                        if let Err(e) = requests.set_pinned_chats(archived, order).await {
                            self.error(t!("chats-move-failed", error = e.message));
                        }
                    }
                    Err(e) => self.status(pin_move_failure(e, up)),
                }
            }
            BackendCommand::FindUsername(username) => {
                let username = username.trim().trim_start_matches('@');
                match requests.search_public_chat(username).await {
                    Ok(chat_id) => self.emit(BackendEvent::OpenChat(chat_id)),
                    Err(e) => {
                        self.emit(BackendEvent::FindFailed(find_failure(username, &e.message)))
                    }
                }
            }
            BackendCommand::LoadProfile(chat_id) => {
                let failed = requests.load_profile(chat_id).await.err();
                self.emit(BackendEvent::ProfileLoaded {
                    chat_id,
                    error: failed.map(|e| e.message),
                });
                self.changed(false, true);
            }
            BackendCommand::LoadSharedMedia {
                chat_id,
                filter,
                from_message_id,
            } => {
                let topic = (self.store.open_chat_id_i64() == chat_id)
                    .then(|| self.store.open_message_topic())
                    .flatten();
                let items = match requests
                    .search_shared_media(chat_id, topic, filter, from_message_id, SHARED_MEDIA_PAGE)
                    .await
                {
                    Ok(items) => items,
                    Err(e) => {
                        self.error(t!("chats-no-shared-media", error = e.message));
                        Vec::new()
                    }
                };
                // Even when it failed, so that nothing stays loading
                self.emit(BackendEvent::SharedMediaLoaded {
                    chat_id,
                    filter,
                    items,
                    append: from_message_id != 0,
                });
            }
            BackendCommand::CountSharedMedia(chat_id) => {
                let topic = (self.store.open_chat_id_i64() == chat_id)
                    .then(|| self.store.open_message_topic())
                    .flatten();
                match requests.count_shared_media(chat_id, topic).await {
                    Ok(counts) => self.emit(BackendEvent::SharedMediaCounted { chat_id, counts }),
                    Err(e) => self.error(t!("chats-no-shared-media", error = e.message)),
                }
            }
            other => unreachable!("{other:?} isn't about a chat"),
        }
    }

    /// Runs `command` and tells how it went. A chat left or deleted while open is closed.
    async fn chat_command(&self, command: ChatCommand, chat_id: i64) {
        let Some(state) = self.store.chat_state(chat_id) else {
            return;
        };
        if let Some(reason) = command.unavailable(&state) {
            self.status(t!(
                "chats-cant-because",
                label = command.label(&state),
                reason = reason
            ));
            return;
        }
        let requests = &self.requests;
        let result = match command {
            ChatCommand::ToggleMute => requests.set_chat_muted(chat_id, !state.is_muted).await,
            ChatCommand::ToggleArchive => {
                requests
                    .set_chat_archived(chat_id, !state.is_archived)
                    .await
            }
            ChatCommand::TogglePin => requests.set_chat_pinned(chat_id, !state.is_pinned).await,
            ChatCommand::ToggleRead => {
                requests
                    .set_chat_read(chat_id, state.is_unread, state.last_message_id)
                    .await
            }
            ChatCommand::ToggleBlock => requests.set_chat_blocked(chat_id, !state.is_blocked).await,
            // Reported step by step, with `BackendCommand::Report`
            ChatCommand::Report => return,
            ChatCommand::ClearHistory => requests.clear_chat_history(chat_id, false).await,
            ChatCommand::ClearHistoryForEveryone => {
                requests.clear_chat_history(chat_id, true).await
            }
            ChatCommand::Remove if state.is_left() => requests.leave_chat(chat_id).await,
            ChatCommand::Remove => requests.delete_chat(chat_id).await,
        };
        match result {
            Ok(()) => {
                if command == ChatCommand::Remove && self.store.open_chat_id_i64() == chat_id {
                    self.store.open_chat(0);
                    self.emit(BackendEvent::ChatClosed(chat_id));
                }
                self.status(format!("{}: {}", state.title, command.done_label(&state)));
            }
            Err(e) => self.error(t!(
                "chats-cant",
                label = command.label(&state),
                error = e.message
            )),
        }
        self.changed(true, true);
    }
}
