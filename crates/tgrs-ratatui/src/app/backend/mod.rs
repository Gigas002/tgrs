//! Between the backend, the shared session and the screen: what the backend says goes to the
//! session, and what the session's updates ask for goes to the backend and the screen.

use std::sync::{Arc, atomic::Ordering};
use tgrs_i18n::t;

use tgrs_app::{
    bridge::{BackendCommand, BackendEvent},
    session::{Action as SessionAction, Effects, Input},
};
use tokio::sync::mpsc::UnboundedSender;

use super::{action::Action, context::AppContext, error::AppError};
use crate::ui::{component_name::ComponentName, terminal};

#[cfg(test)]
mod tests;

/// Merges the store updates that come one after another: Telegram sends long bursts of
/// them, and each makes the session read the chat list again.
pub(super) fn fold_updates(events: impl IntoIterator<Item = BackendEvent>) -> Vec<BackendEvent> {
    let mut folded: Vec<BackendEvent> = Vec::new();
    for event in events {
        if let BackendEvent::StoreUpdated { sidebar, timeline } = &event
            && let Some(BackendEvent::StoreUpdated {
                sidebar: any_sidebar,
                timeline: any_timeline,
            }) = folded.last_mut()
        {
            *any_sidebar |= sidebar;
            *any_timeline |= timeline;
        } else {
            folded.push(event);
        }
    }
    folded
}

/// Tells the session what the backend said; what only a terminal does is done here.
pub(super) fn handle_event(app_context: &Arc<AppContext>, event: BackendEvent) {
    match event {
        // The built-in explorer takes the dialog's place
        BackendEvent::NoFileDialog => {
            app_context
                .file_dialog_missing
                .store(true, Ordering::Release);
            for action in [
                Action::StatusMessage(t!("tui-builtin-explorer").into()),
                Action::ShowFileUploadExplorer,
            ] {
                let _ = app_context.action_tx().send(action);
            }
        }
        #[cfg(feature = "media-preview")]
        BackendEvent::FileReady { file_id, path } => {
            super::media::file_ready(app_context, file_id, Ok(path));
        }
        #[cfg(feature = "media-preview")]
        BackendEvent::FileFailed { file_id, message } => {
            super::media::file_ready(app_context, file_id, Err(message));
        }
        event => {
            let counted = matches!(event, BackendEvent::UnreadCount(_));
            app_context.act(SessionAction::Backend(event));
            if counted && app_context.notifications().unread_in_title {
                let title = app_context.session().window_title();
                terminal::set_window_title(&title);
            }
        }
    }
}

/// Does what the session's updates left to do: `commands` for the backend, and actions for
/// the screen through `update`, until none of them changes the session again.
pub(super) fn apply_effects(
    app_context: &AppContext,
    commands: &UnboundedSender<BackendCommand>,
    update: &mut dyn FnMut(Action),
) -> Result<(), AppError> {
    loop {
        let effects = app_context.take_effects();
        if effects.is_empty() {
            return Ok(());
        }
        for effects in effects {
            apply(app_context, commands, update, effects)?;
        }
    }
}

fn apply(
    app_context: &AppContext,
    commands: &UnboundedSender<BackendCommand>,
    update: &mut dyn FnMut(Action),
    effects: Effects,
) -> Result<(), AppError> {
    // First, so that a closing popup gives the focus back before it is moved
    update(Action::SessionChanged);
    for (input, text) in effects.inputs {
        update(Action::SetInput(input, text));
    }
    let mut focus = match effects.focus {
        Some(Input::Composer) => Some(ComponentName::Prompt),
        Some(Input::ChatFilter) => Some(ComponentName::ChatList),
        // A popup has the focus while it is open
        _ => None,
    };
    for command in effects.commands {
        if let BackendCommand::OpenChat(chat_id) = command {
            focus = Some(opened_focus(app_context, chat_id));
        }
        commands.send(command)?;
    }
    if let Some(scroll) = effects.scroll {
        update(Action::Scroll(scroll));
    }
    if let Some(pane) = focus {
        update(Action::FocusUnderPopup(pane));
    }
    let status = app_context.session().status.take();
    if let Some(status) = status {
        update(if status.is_error {
            Action::ErrorMessage(status.text)
        } else {
            Action::StatusMessage(status.text)
        });
    }
    Ok(())
}

/// Where the focus goes when a chat opens: to its messages for a message in it, to a
/// forum's topics, or to the prompt.
fn opened_focus(app_context: &AppContext, chat_id: i64) -> ComponentName {
    if app_context.session().timeline.pending_jump.is_some() {
        ComponentName::Chat
    } else if app_context.store().is_forum(chat_id) {
        ComponentName::TopicList
    } else {
        ComponentName::Prompt
    }
}
