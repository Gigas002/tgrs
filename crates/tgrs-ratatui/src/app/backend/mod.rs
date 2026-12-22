//! Between the TUI's [`Action`]s and the shared backend: what an action asks of Telegram,
//! and what the backend's answers do on screen.

use std::sync::{Arc, atomic::Ordering};

use tgrs_app::{
    bridge::{BackendCommand, BackendEvent, Panel},
    notifier,
};
use tgrs_core::model::{ReportStep, SignInAlert, TdChatList, TdMessageReplyToMessage};

use super::{
    action::{Action, PickerKind, ReactionChoice},
    context::AppContext,
};
use crate::ui::{component_name::ComponentName, terminal};

#[cfg(test)]
mod tests;

/// What `action` asks of the backend; `None` when it's only about the screen.
pub(super) fn command_for(app_context: &AppContext, action: &Action) -> Option<BackendCommand> {
    let store = app_context.store();
    let chat_id = store.open_chat_id_i64();
    let answered = |reply_to: &Option<TdMessageReplyToMessage>| {
        reply_to.as_ref().map(|reply| reply.message_id)
    };
    Some(match action {
        Action::Typing => BackendCommand::Typing,
        Action::SendMessage(text, reply_to) => BackendCommand::SendMessage {
            text: text.clone(),
            reply_to: answered(reply_to),
            edit_id: None,
            silent: store.take_send_silently(),
        },
        Action::SendMessageEdited(message_id, text) => BackendCommand::SendMessage {
            text: text.clone(),
            reply_to: None,
            edit_id: Some(*message_id),
            silent: false,
        },
        Action::SendFile(path, caption, reply_to, send_as) => BackendCommand::SendFiles {
            paths: vec![path.clone()],
            send_as: *send_as,
            caption: caption.clone(),
            reply_to: answered(reply_to),
            silent: store.take_send_silently(),
        },
        Action::SendAlbum(paths, caption, reply_to, send_as) => BackendCommand::SendFiles {
            paths: paths.clone(),
            send_as: *send_as,
            caption: caption.clone(),
            reply_to: answered(reply_to),
            silent: store.take_send_silently(),
        },
        // Answers the message being replied to, like a text message would
        Action::SendSticker(sticker) => BackendCommand::SendSticker {
            sticker: sticker.clone(),
            reply_to: Some(store.reply_message_id().as_i64()).filter(|id| *id > 0),
            silent: store.take_send_silently(),
        },
        Action::SaveDraft(chat_id, topic_id, text) => BackendCommand::SaveDraft {
            chat_id: *chat_id,
            topic_id: *topic_id,
            text: text.clone(),
        },
        Action::SetReaction(message_id, emoji, add) => BackendCommand::SetReaction {
            chat_id,
            message_id: *message_id,
            emoji: emoji.clone(),
            add: *add,
        },
        Action::DeleteMessages(message_ids, revoke) => BackendCommand::DeleteMessages {
            chat_id,
            message_ids: message_ids.clone(),
            revoke: *revoke,
        },
        Action::ForwardMessages(request) => BackendCommand::ForwardMessages {
            from_chat_id: request.from_chat_id,
            to_chat_id: request.to_chat_id,
            message_ids: request.message_ids.clone(),
            send_copy: request.send_copy,
        },
        Action::ViewAllMessages => BackendCommand::ViewMessages,

        Action::LoadChats(list) => BackendCommand::LoadMoreChats(*list == TdChatList::Archive),
        Action::GetChatHistory => BackendCommand::LoadMoreHistory,
        Action::GetChatHistoryNewer => BackendCommand::LoadNewerHistory,
        Action::JumpToMessage(message_id) => BackendCommand::JumpToMessage(*message_id),
        Action::LoadPinnedMessages => BackendCommand::LoadPinnedMessages,
        Action::LoadForumTopics => BackendCommand::LoadTopics,
        Action::SearchChatMessages(query) => BackendCommand::SearchMessages(query.clone()),

        Action::LoadReactions(message_id) => BackendCommand::LoadReactions {
            chat_id,
            message_id: *message_id,
        },
        Action::SetPinned(message_id, pin) => BackendCommand::PinMessage {
            chat_id,
            message_id: *message_id,
            pin: *pin,
        },
        Action::CopyMessageLink(message_id) => BackendCommand::CopyMessageLink {
            chat_id,
            message_id: *message_id,
        },
        Action::SendReport(request) => BackendCommand::Report(request.clone()),
        Action::LoadStickerSets => BackendCommand::LoadStickerSets,
        Action::LoadStickerSet(set_id) => BackendCommand::LoadStickerSet(*set_id),

        Action::RunChatCommand(command, chat_id) => BackendCommand::Chat {
            command: *command,
            chat_id: *chat_id,
        },
        Action::MoveChat(chat_id, up) => BackendCommand::MovePinnedChat {
            chat_id: *chat_id,
            up: *up,
        },
        Action::FindChat(username) => BackendCommand::FindUsername(username.clone()),
        Action::ShowProfileFor(chat_id) => BackendCommand::LoadProfile(*chat_id),
        Action::ShowEditProfile => match store.me() {
            0 => return None,
            me => BackendCommand::LoadProfile(me),
        },
        Action::SaveProfile(changes) => BackendCommand::SaveProfile(changes.clone()),

        Action::ShowSessions => BackendCommand::LoadSessions,
        Action::TerminateSession(id, name) => BackendCommand::TerminateSession {
            id: *id,
            name: name.clone(),
        },
        Action::TerminateOtherSessions => BackendCommand::TerminateAllOtherSessions,
        Action::ConfirmSession(id, name) => BackendCommand::ConfirmSession {
            id: *id,
            name: name.clone(),
        },
        Action::ShowBlockedList => BackendCommand::LoadBlocked,
        Action::UnblockSender(sender) => BackendCommand::UnblockSender(*sender),
        Action::ShowNotificationSettings => BackendCommand::LoadNotificationSettings(Some(chat_id)),
        Action::SetNotificationOption(target, option, value) => {
            BackendCommand::SetNotificationOption {
                target: *target,
                option: *option,
                value: *value,
                chat_id: Some(chat_id),
            }
        }
        Action::ShowPrivacy => BackendCommand::LoadPrivacy,
        Action::SetPrivacyRules(setting, rules) => {
            BackendCommand::SetPrivacyRules(*setting, rules.clone())
        }
        Action::SetShowReadDate(show) => BackendCommand::SetShowReadDate(*show),
        Action::ShowStorage => BackendCommand::LoadStorage,
        Action::ClearCache(chat_id) => BackendCommand::ClearCache(*chat_id),

        Action::OpenMedia(message_id) => BackendCommand::OpenMedia(*message_id),
        Action::DownloadMedia(message_id) => BackendCommand::SaveMedia(*message_id),
        Action::FetchMedia(file_id, purpose) => BackendCommand::ResumeTransfer(*file_id, *purpose),
        Action::PauseDownload(file_id) => BackendCommand::PauseTransfer(*file_id),
        Action::CancelDownload(file_id) => BackendCommand::CancelTransfer(*file_id),
        Action::OpenUrl(url) => BackendCommand::OpenUrl(url.clone()),
        _ => return None,
    })
}

/// Whether `command` answers the message being replied to: the reply is over then.
pub(super) fn ends_reply(command: &BackendCommand) -> bool {
    matches!(
        command,
        BackendCommand::SendMessage { edit_id: None, .. }
            | BackendCommand::SendFiles {
                reply_to: Some(_),
                ..
            }
            | BackendCommand::SendSticker {
                reply_to: Some(_),
                ..
            }
    )
}

/// Shows what the backend said.
pub(super) fn handle_event(app_context: &Arc<AppContext>, event: BackendEvent) {
    let store = app_context.store();
    let send = |action| {
        let _ = app_context.action_tx().send(action);
    };
    match event {
        BackendEvent::StoreUpdated { .. } => send(Action::ChatHistoryAppended),
        BackendEvent::Status(text, _) => send(Action::StatusMessage(text)),
        BackendEvent::FilesPicked(paths) => send(Action::UploadFiles(paths)),
        BackendEvent::NoFileDialog => {
            app_context
                .file_dialog_missing
                .store(true, Ordering::Release);
            send(Action::StatusMessage(
                "No file dialog on this desktop: using the built-in explorer".into(),
            ));
            send(Action::ShowFileUploadExplorer);
        }
        BackendEvent::OpenChat(chat_id) => send(Action::OpenChatById(chat_id)),
        BackendEvent::ChatClosed(_) => send(Action::HideChatWindowReply),
        BackendEvent::FindFailed(message) => send(Action::FindChatFailed(message)),
        BackendEvent::UnreadCount(unread) => {
            if app_context.notifications().unread_in_title {
                terminal::set_window_title(&notifier::window_title(unread));
            }
        }
        BackendEvent::NewSignIn(alert) => send(Action::StatusMessage(sign_in_message(&alert))),
        BackendEvent::ReportStepped(ReportStep::Done) => send(Action::HideReport),
        BackendEvent::ReportStepped(step) => send(Action::ReportStepped(step)),
        BackendEvent::ReportFailed(message) => send(Action::ReportFailed(message)),
        BackendEvent::ProfileLoaded {
            chat_id,
            error: None,
        } => {
            send(Action::ProfileLoaded(chat_id));
            if chat_id == store.me() {
                send(Action::EditProfileLoaded);
            }
        }
        BackendEvent::ProfileLoaded { error: Some(e), .. } => {
            let editing = app_context.focused_component() == Some(ComponentName::EditProfile);
            send(if editing {
                Action::EditProfileFailed(None, format!("Can't load your bio: {e}"))
            } else {
                Action::StatusMessage(format!("No profile: {e}"))
            });
        }
        BackendEvent::ProfileSaved => send(Action::ProfileSaved),
        BackendEvent::ProfileNotSaved { field, message } => {
            send(Action::EditProfileFailed(Some(field), message));
        }
        BackendEvent::PanelFailed(panel) => send(match panel {
            Panel::Sessions => Action::HideSessions,
            Panel::Storage => Action::HideStorage,
            Panel::Blocked => Action::HideBlockedList,
            Panel::Privacy => Action::HidePrivacy,
            Panel::Notifications => Action::HideNotificationSettings,
        }),
        BackendEvent::SearchResults(found) => send(Action::SearchResults(found)),
        BackendEvent::JumpToMessage {
            chat_id,
            message_id,
        } => {
            // Left meanwhile, or the message is gone
            if chat_id == store.open_chat_id_i64() && store.get_message(message_id).is_some() {
                store.set_jump_target_message_id_i64(message_id);
            }
            send(Action::JumpCompleted(message_id));
            send(Action::ChatHistoryAppended);
        }
        BackendEvent::PinnedLoaded(_) => app_context.mark_dirty(),
        BackendEvent::ReactionsLoaded {
            message_id, emojis, ..
        } => send(reaction_picker(app_context, message_id, emojis)),
        BackendEvent::StickerSetsLoaded(sets) => send(Action::StickerSetsLoaded(sets)),
        BackendEvent::StickerSetLoaded(set) => send(Action::StickerSetLoaded(set)),
        BackendEvent::SessionsLoaded(sessions) => send(Action::SessionsLoaded(sessions)),
        BackendEvent::StorageLoaded(usage) => send(Action::StorageLoaded(usage)),
        BackendEvent::BlockedLoaded(blocked) => send(Action::BlockedListLoaded(blocked)),
        BackendEvent::PrivacyLoaded(settings) => send(Action::PrivacyLoaded(settings)),
        BackendEvent::NotificationSettingsLoaded(settings) => {
            send(Action::NotificationSettingsLoaded(settings));
        }
        #[cfg(feature = "media-preview")]
        BackendEvent::FileReady { file_id, path } => {
            super::media::file_ready(app_context, file_id, Ok(path));
        }
        #[cfg(feature = "media-preview")]
        BackendEvent::FileFailed { file_id, message } => {
            super::media::file_ready(app_context, file_id, Err(message));
        }
        #[cfg(not(feature = "media-preview"))]
        BackendEvent::FileReady { .. } | BackendEvent::FileFailed { .. } => {}
        // Signing in happens before the TUI starts, and it asks for none of the others
        BackendEvent::AuthPrompt(_)
        | BackendEvent::AuthError(_)
        | BackendEvent::GlobalSearchResults(_)
        | BackendEvent::SharedMediaLoaded { .. }
        | BackendEvent::InlineResultsLoaded(_)
        | BackendEvent::InlineQueryFailed { .. } => {}
    }
}

/// The reaction picker for a message: our reactions first (picking one
/// removes it), then the ones the chat allows.
fn reaction_picker(app_context: &AppContext, message_id: i64, available: Vec<String>) -> Action {
    let mut reactions: Vec<ReactionChoice> = app_context
        .store()
        .get_message(message_id)
        .map(|message| {
            message
                .reactions()
                .iter()
                .filter(|reaction| reaction.chosen && reaction.is_emoji())
                .map(|reaction| ReactionChoice {
                    emoji: reaction.emoji.clone(),
                    chosen: true,
                })
                .collect()
        })
        .unwrap_or_default();
    for emoji in available {
        if !reactions.iter().any(|reaction| reaction.emoji == emoji) {
            reactions.push(ReactionChoice {
                emoji,
                chosen: false,
            });
        }
    }
    Action::ShowPicker(PickerKind::Reactions {
        message_id,
        reactions,
    })
}

/// The status bar warning about a new sign-in.
fn sign_in_message(alert: &SignInAlert) -> String {
    format!("{}. Not you? Review sessions with space d.", alert.text())
}
