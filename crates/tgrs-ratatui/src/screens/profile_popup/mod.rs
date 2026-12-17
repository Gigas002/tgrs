//! Popup showing a chat's profile: a user's name, usernames, phone and bio,
//! or a group's or channel's description and member count. Read only.
//!
//! ```text
//! ┌ 👤 Ferris ─────────────────────────────────────┐
//! │ Username  @ferris                              │
//! │      Bio  A crab who writes Rust, wrapped      │
//! │           under its label                      │
//! │       ID  5                                    │
//! └────────────────────────────────────────────────┘
//! ```

use crate::{
    app::action::Action,
    app::context::AppContext,
    ui::component_traits::{Component, HandleFocus},
};
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::{Frame, layout::Rect};
use std::{io, sync::Arc};
use tgrs_core::model::Profile;
use tokio::sync::mpsc::UnboundedSender;

/// The profile popup.
pub struct ProfilePopup {
    app_context: Arc<AppContext>,
    name: String,
    action_tx: Option<UnboundedSender<Action>>,
    focused: bool,
    /// The chat whose profile is shown, while it's shown.
    chat_id: Option<i64>,
    profile: Option<Profile>,
    /// Lines scrolled past at the top.
    scroll: usize,
    /// Lines that don't fit, from the most recent draw.
    max_scroll: usize,
    /// Popup bounds from the most recent draw.
    last_popup: Option<Rect>,
}

impl ProfilePopup {
    /// The profile popup, closed, reading `app_context`.
    pub fn new(app_context: Arc<AppContext>) -> Self {
        ProfilePopup {
            app_context,
            name: String::new(),
            action_tx: None,
            focused: false,
            chat_id: None,
            profile: None,
            scroll: 0,
            max_scroll: 0,
            last_popup: None,
        }
    }

    /// Sets the name it is known by in logs.
    pub fn with_name(mut self, name: impl AsRef<str>) -> Self {
        self.name = name.as_ref().to_string();
        self
    }

    /// Re-reads the profile from the store, which fills in as TDLib answers.
    fn refresh(&mut self) {
        self.profile = self
            .chat_id
            .and_then(|chat_id| self.app_context.store().profile(chat_id));
    }

    fn scroll_by(&mut self, down: bool) {
        self.scroll = if down {
            (self.scroll + 1).min(self.max_scroll)
        } else {
            self.scroll.saturating_sub(1)
        };
    }

    #[cfg(test)]
    fn shown(&self) -> Option<&Profile> {
        self.profile.as_ref()
    }
}

impl HandleFocus for ProfilePopup {
    fn focus(&mut self) {
        self.focused = true;
    }

    fn unfocus(&mut self) {
        self.focused = false;
    }
}

impl Component for ProfilePopup {
    fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> io::Result<()> {
        self.action_tx = Some(tx);
        Ok(())
    }

    fn update(&mut self, action: Action) {
        match action {
            Action::ShowProfileFor(chat_id) => {
                self.chat_id = Some(chat_id);
                self.scroll = 0;
                self.refresh();
            }
            Action::ProfileLoaded(chat_id) if self.chat_id == Some(chat_id) => self.refresh(),
            Action::HideProfile => {
                self.chat_id = None;
                self.profile = None;
            }
            Action::ProfileScrollDown => self.scroll_by(true),
            Action::ProfileScrollUp => self.scroll_by(false),
            _ => {}
        }
    }

    fn handle_mouse_events(&mut self, mouse: MouseEvent) -> io::Result<Option<Action>> {
        let Some(popup) = self.last_popup else {
            return Ok(None);
        };
        match mouse.kind {
            MouseEventKind::ScrollUp => self.scroll_by(false),
            MouseEventKind::ScrollDown => self.scroll_by(true),
            MouseEventKind::Down(MouseButton::Left) => {
                let inside = mouse.column >= popup.x
                    && mouse.column < popup.right()
                    && mouse.row >= popup.y
                    && mouse.row < popup.bottom();
                if !inside {
                    return Ok(Some(Action::HideProfile));
                }
            }
            _ => {}
        }
        Ok(None)
    }

    fn draw(&mut self, frame: &mut Frame<'_>, area: Rect) -> io::Result<()> {
        self.refresh();
        let Some(vm) = view_model::build(self) else {
            return Ok(());
        };
        let (popup, max_scroll) =
            view::draw(frame, area, self.app_context.theme(), &vm, self.scroll);
        self.max_scroll = max_scroll;
        self.scroll = self.scroll.min(max_scroll);
        self.last_popup = Some(popup);
        Ok(())
    }
}

pub mod view;
pub mod view_model;

#[cfg(test)]
mod tests;
