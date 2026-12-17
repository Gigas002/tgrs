//! Popup to open a chat by its public username: a person's, bot's, group's
//! or channel's, whether or not it's in the chat list yet.
//!
//! ```text
//! ┌ Open chat by username ─────────────────────────────┐
//! │ @ ferris▏                                          │
//! │ enter opens the chat, esc closes                   │
//! └────────────────────────────────────────────────────┘
//! ```

use crate::{
    app::action::Action,
    app::context::AppContext,
    ui::component_traits::{Component, HandleFocus},
    ui::text_input::TextInput,
};
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::{Frame, layout::Rect};
use std::{io, sync::Arc};
use tgrs_core::model::parse_username;
use tokio::sync::mpsc::UnboundedSender;

/// Shown when what was typed can't be a username.
pub const INVALID: &str = "A username has 4-32 letters, digits or _";

/// What to tell when TDLib can't find the chat of `@username`.
pub fn failure_message(username: &str, error: &str) -> String {
    if error.contains("NOT_OCCUPIED") || error.contains("not found") {
        format!("No one is @{username}")
    } else if error.contains("INVALID") {
        format!("@{username} isn't a valid username")
    } else {
        format!("Can't find @{username}: {error}")
    }
}

/// What's under the input.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Status {
    Hint,
    Searching,
    Error(String),
}

/// The find chat popup.
pub struct FindChat {
    app_context: Arc<AppContext>,
    name: String,
    action_tx: Option<UnboundedSender<Action>>,
    focused: bool,
    input: TextInput,
    status: Status,
    /// Popup bounds from the most recent draw.
    last_popup: Option<Rect>,
}

impl FindChat {
    /// The find chat popup, closed, reading `app_context`.
    pub fn new(app_context: Arc<AppContext>) -> Self {
        FindChat {
            app_context,
            name: String::new(),
            action_tx: None,
            focused: false,
            input: TextInput::default(),
            status: Status::Hint,
            last_popup: None,
        }
    }

    /// Sets the name it is known by in logs.
    pub fn with_name(mut self, name: impl AsRef<str>) -> Self {
        self.name = name.as_ref().to_string();
        self
    }

    fn send(&self, action: Action) {
        if let Some(tx) = self.action_tx.as_ref() {
            let _ = tx.send(action);
        }
    }

    fn reset(&mut self) {
        self.input.clear();
        self.status = Status::Hint;
    }

    /// Looks the username up, unless it can't be one.
    fn confirm(&mut self) {
        if self.status == Status::Searching {
            return;
        }
        match parse_username(self.input.text()) {
            Some(username) => {
                self.status = Status::Searching;
                self.send(Action::FindChat(username));
            }
            None => self.status = Status::Error(INVALID.to_owned()),
        }
    }
}

impl HandleFocus for FindChat {
    fn focus(&mut self) {
        self.focused = true;
    }

    fn unfocus(&mut self) {
        self.focused = false;
    }
}

impl Component for FindChat {
    fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> io::Result<()> {
        self.action_tx = Some(tx);
        Ok(())
    }

    fn update(&mut self, action: Action) {
        match action {
            Action::ShowFindChat | Action::HideFindChat => self.reset(),
            Action::FindChatConfirm => self.confirm(),
            Action::FindChatFailed(message) => self.status = Status::Error(message),
            // Typing waits for the answer to a lookup
            Action::Key(key, modifiers) if self.status != Status::Searching => {
                if self.input.handle_key(key, modifiers) {
                    self.status = Status::Hint;
                }
            }
            Action::Paste(text) if self.status != Status::Searching => {
                self.input.insert(&text);
                self.status = Status::Hint;
            }
            _ => {}
        }
    }

    fn handle_mouse_events(&mut self, mouse: MouseEvent) -> io::Result<Option<Action>> {
        let Some(popup) = self.last_popup else {
            return Ok(None);
        };
        let inside = mouse.column >= popup.x
            && mouse.column < popup.right()
            && mouse.row >= popup.y
            && mouse.row < popup.bottom();
        if mouse.kind == MouseEventKind::Down(MouseButton::Left) && !inside {
            return Ok(Some(Action::HideFindChat));
        }
        Ok(None)
    }

    fn draw(&mut self, frame: &mut Frame<'_>, area: Rect) -> io::Result<()> {
        let vm = view_model::build(self);
        self.last_popup = Some(view::draw(frame, area, self.app_context.theme(), &vm));
        Ok(())
    }
}

pub mod view;
pub mod view_model;

#[cfg(test)]
mod tests;
