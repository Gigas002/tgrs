//! Popup listing your active sessions, to log other devices out or confirm
//! a new sign-in as yours.
//!
//! ```text
//! ┌ Sessions (2) ───────────────────────────────────────┐
//! │ ▸ 💻 tgrs · Linux · Berlin · online (this app)      │
//! │   📱 Telegram Android · Pixel · Berlin · yesterday  │
//! └─────────────────────────────────────────────────────┘
//! ```

use crate::{
    app::action::Action,
    app::context::AppContext,
    ui::component_name::ComponentName,
    ui::component_traits::{Component, HandleFocus},
};
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::{Frame, layout::Rect};
use std::{io, sync::Arc};
use tgrs_core::model::SessionEntry;
use tokio::sync::mpsc::UnboundedSender;

/// Said when trying to end this app's own session here.
pub const CURRENT_SESSION: &str = "This is tgrs's own session: `tgrs logout` ends it.";

/// What a second press of the same key will end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Armed {
    One(i64),
    AllOthers,
}

/// The sessions popup.
pub struct Sessions {
    app_context: Arc<AppContext>,
    name: String,
    action_tx: Option<UnboundedSender<Action>>,
    focused: bool,
    visible: bool,
    /// None while loading.
    entries: Option<Vec<SessionEntry>>,
    selected: usize,
    armed: Option<Armed>,
    /// Popup bounds and first visible row from the most recent draw.
    last_popup: Option<(Rect, usize)>,
}

impl Sessions {
    /// The sessions popup, closed, reading `app_context`.
    pub fn new(app_context: Arc<AppContext>) -> Self {
        Sessions {
            app_context,
            name: String::new(),
            action_tx: None,
            focused: false,
            visible: false,
            entries: None,
            selected: 0,
            armed: None,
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

    fn len(&self) -> usize {
        self.entries.as_ref().map_or(0, Vec::len)
    }

    fn selected_entry(&self) -> Option<&SessionEntry> {
        self.entries.as_ref()?.get(self.selected)
    }

    fn move_selection(&mut self, forward: bool) {
        let len = self.len();
        if len > 0 {
            self.armed = None;
            self.selected = if forward {
                (self.selected + 1) % len
            } else {
                (self.selected + len - 1) % len
            };
        }
    }

    /// Ends the highlighted session on the second press; it leaves the list
    /// right away.
    fn terminate(&mut self) {
        let Some(entry) = self.selected_entry().cloned() else {
            return;
        };
        if entry.is_current {
            self.armed = None;
            self.send(Action::StatusMessage(CURRENT_SESSION.into()));
            return;
        }
        if self.armed != Some(Armed::One(entry.id)) {
            self.armed = Some(Armed::One(entry.id));
            return;
        }
        self.armed = None;
        if let Some(entries) = self.entries.as_mut() {
            entries.remove(self.selected);
            self.selected = self.selected.min(entries.len().saturating_sub(1));
        }
        self.send(Action::TerminateSession(entry.id, entry.application));
    }

    /// Ends every session but this app's on the second press.
    fn terminate_others(&mut self) {
        let Some(entries) = self.entries.as_ref() else {
            return;
        };
        if entries.iter().all(|entry| entry.is_current) {
            self.armed = None;
            self.send(Action::StatusMessage("No other sessions.".into()));
            return;
        }
        if self.armed != Some(Armed::AllOthers) {
            self.armed = Some(Armed::AllOthers);
            return;
        }
        self.armed = None;
        if let Some(entries) = self.entries.as_mut() {
            entries.retain(|entry| entry.is_current);
        }
        self.selected = 0;
        self.send(Action::TerminateOtherSessions);
    }

    /// Confirms the highlighted new sign-in as yours.
    fn confirm(&mut self) {
        self.armed = None;
        let Some(entry) = self.entries.as_mut().and_then(|e| e.get_mut(self.selected)) else {
            return;
        };
        if !entry.is_unconfirmed {
            self.send(Action::StatusMessage(
                "Only new sign-ins need confirming.".into(),
            ));
            return;
        }
        entry.is_unconfirmed = false;
        let action = Action::ConfirmSession(entry.id, entry.application.clone());
        self.send(action);
    }

    /// The shortest key bound to `action` in this popup.
    fn key_of(&self, action: Action) -> Option<String> {
        let mut keys = self
            .app_context
            .keymap_config()
            .get_key_of_single_action(ComponentName::Sessions, action);
        keys.sort_by_key(|key| key.to_string().len());
        keys.first().map(ToString::to_string)
    }

    #[cfg(test)]
    fn ids(&self) -> Vec<i64> {
        self.entries
            .iter()
            .flatten()
            .map(|entry| entry.id)
            .collect()
    }
}

impl HandleFocus for Sessions {
    fn focus(&mut self) {
        self.focused = true;
    }

    fn unfocus(&mut self) {
        self.focused = false;
    }
}

impl Component for Sessions {
    fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> io::Result<()> {
        self.action_tx = Some(tx);
        Ok(())
    }

    fn update(&mut self, action: Action) {
        match action {
            Action::ShowSessions => {
                self.visible = true;
                self.entries = None;
                self.selected = 0;
                self.armed = None;
            }
            Action::HideSessions => {
                self.visible = false;
                self.entries = None;
                self.armed = None;
            }
            Action::SessionsLoaded(entries) if self.visible => {
                self.selected = self.selected.min(entries.len().saturating_sub(1));
                self.entries = Some(entries);
                self.armed = None;
            }
            Action::SessionsNext => self.move_selection(true),
            Action::SessionsPrevious => self.move_selection(false),
            Action::SessionsTerminate => self.terminate(),
            Action::SessionsTerminateOthers => self.terminate_others(),
            Action::SessionsConfirm => self.confirm(),
            _ => {}
        }
    }

    fn handle_mouse_events(&mut self, mouse: MouseEvent) -> io::Result<Option<Action>> {
        let Some((popup, offset)) = self.last_popup else {
            return Ok(None);
        };
        match mouse.kind {
            MouseEventKind::ScrollUp => self.move_selection(false),
            MouseEventKind::ScrollDown => self.move_selection(true),
            MouseEventKind::Down(MouseButton::Left) => {
                let inside = mouse.column >= popup.x
                    && mouse.column < popup.right()
                    && mouse.row >= popup.y
                    && mouse.row < popup.bottom();
                if !inside {
                    return Ok(Some(Action::HideSessions));
                }
                if mouse.row > popup.y && mouse.row + 1 < popup.bottom() {
                    let index = offset + usize::from(mouse.row - popup.y - 1);
                    if index < self.len() && index != self.selected {
                        self.selected = index;
                        self.armed = None;
                    }
                }
            }
            _ => {}
        }
        Ok(None)
    }

    fn draw(&mut self, frame: &mut Frame<'_>, area: Rect) -> io::Result<()> {
        let app_context = Arc::clone(&self.app_context);
        let theme = app_context.theme();
        if let Some(vm) = view_model::build(self) {
            self.last_popup = Some(view::draw(frame, area, theme, &vm));
        }
        Ok(())
    }
}

pub mod view;
pub mod view_model;

#[cfg(test)]
mod tests;
