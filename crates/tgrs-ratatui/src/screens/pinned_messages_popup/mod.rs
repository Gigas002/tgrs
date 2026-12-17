//! The pinned messages of the open chat, one at a time in a popup, newest first: older
//! and newer with the arrows, Enter jumps to it in the chat.
//!
//! ```text
//! ┌──────────────── 1/3 ────────────────┐
//! │Pinned messages:                     │
//! │Ada   12:30                          │
//! │the pinned message                   │
//! │                                     │
//! │ ↑/k older  ↓/j newer  Enter jump  … │
//! └─────────────────────────────────────┘
//! ```

use crate::{
    app::action::Action,
    app::context::AppContext,
    ui::component_traits::{Component, HandleFocus},
    ui::mouse::{self, MouseHit},
};
use crossterm::event::MouseEvent;
use ratatui::{Frame, layout::Rect};
use std::io;
use std::sync::Arc;
use tgrs_core::model::MessageEntry;
use tokio::sync::mpsc::UnboundedSender;

/// Modal popup listing pinned messages for the open chat (newest first).
pub struct PinnedMessagesPopup {
    app_context: Arc<AppContext>,
    name: String,
    action_tx: Option<UnboundedSender<Action>>,
    focused: bool,
    visible: bool,
    messages: Vec<MessageEntry>,
    index: usize,
    /// Where the popup was drawn, for mouse clicks.
    last_popup: Option<Rect>,
}

impl PinnedMessagesPopup {
    /// The pinned messages popup, closed, reading `app_context`.
    pub fn new(app_context: Arc<AppContext>) -> Self {
        PinnedMessagesPopup {
            app_context,
            name: String::new(),
            action_tx: None,
            focused: false,
            visible: false,
            messages: Vec::new(),
            index: 0,
            last_popup: None,
        }
    }

    /// Sets the name it is known by in logs.
    pub fn with_name(mut self, name: impl AsRef<str>) -> Self {
        self.name = name.as_ref().to_string();
        self
    }

    fn reload_from_context(&mut self) {
        self.messages = self.app_context.store().open_chat_pinned_snapshot();
        self.index = self.index.min(self.messages.len().saturating_sub(1));
        self.visible = !self.messages.is_empty();
    }

    fn go_previous(&mut self) {
        if self.messages.is_empty() {
            return;
        }
        let max = self.messages.len() - 1;
        self.index = (self.index + 1).min(max);
    }

    fn go_next(&mut self) {
        self.index = self.index.saturating_sub(1);
    }

    fn current_message_id(&self) -> Option<i64> {
        self.messages.get(self.index).map(MessageEntry::id)
    }

    /// Media handlers use `get_message` on the open-chat cache; pinned-only entries may be absent.
    fn ensure_current_in_open_cache(&self) {
        let Some(entry) = self.messages.get(self.index) else {
            return;
        };
        let tg = self.app_context.store();
        let mut store = tg.open_chat_messages();
        if store.get_message(entry.id()).is_none() {
            store.insert_messages(std::iter::once(entry.clone()));
        }
    }
}

impl HandleFocus for PinnedMessagesPopup {
    fn focus(&mut self) {
        self.focused = true;
    }

    fn unfocus(&mut self) {
        self.focused = false;
    }
}

impl Component for PinnedMessagesPopup {
    fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> io::Result<()> {
        self.action_tx = Some(tx);
        Ok(())
    }

    fn update(&mut self, action: Action) {
        match action {
            Action::ShowPinnedMessagesPopup => {
                self.reload_from_context();
            }
            Action::HidePinnedMessagesPopup => {
                self.visible = false;
                self.last_popup = None;
            }
            Action::PinnedPopupPrevious => self.go_previous(),
            Action::PinnedPopupNext => self.go_next(),
            Action::PinnedPopupConfirmJump => {
                if let (Some(id), Some(tx)) = (self.current_message_id(), self.action_tx.as_ref()) {
                    let _ = tx.send(Action::JumpToMessage(id));
                    let _ = tx.send(Action::HidePinnedMessagesPopup);
                }
            }
            Action::PinnedPopupOpenMedia => {
                self.ensure_current_in_open_cache();
                let Some(entry) = self.messages.get(self.index) else {
                    return;
                };
                let Some(tx) = self.action_tx.as_ref() else {
                    return;
                };
                let _ = tx.send(match entry.media() {
                    None => Action::StatusMessage("This message has no media.".into()),
                    Some(_) => Action::OpenMedia(entry.id()),
                });
            }
            Action::LoadPinnedMessages if self.visible => {
                self.reload_from_context();
            }
            _ => {}
        }
    }

    /// The wheel goes to older (up) or newer messages; a click outside closes.
    fn handle_mouse_events(&mut self, mouse: MouseEvent) -> io::Result<Option<Action>> {
        let Some(popup) = self.last_popup else {
            return Ok(None);
        };
        match mouse::list_hit(mouse, popup, 0) {
            MouseHit::Previous => self.go_previous(),
            MouseHit::Next => self.go_next(),
            MouseHit::Outside => return Ok(Some(Action::HidePinnedMessagesPopup)),
            MouseHit::Line(_) | MouseHit::None => {}
        }
        Ok(None)
    }

    fn draw(&mut self, frame: &mut Frame<'_>, area: Rect) -> io::Result<()> {
        if let Some(vm) = view_model::build(self) {
            self.last_popup = Some(view::draw(frame, area, self.app_context.theme(), &vm));
        }
        Ok(())
    }
}

pub mod view;
pub mod view_model;
