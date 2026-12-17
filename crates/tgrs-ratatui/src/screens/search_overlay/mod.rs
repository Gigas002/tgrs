//! Server-side search overlay: query input and results list; jump to message on select.
//!
//! ```text
//! ┌ Search messages (server) ─────────────────────┐
//! │┌ Query (Enter to search) ────────────────────┐│
//! ││rust_                                        ││
//! │└─────────────────────────────────────────────┘│
//! │┌ Results (Enter to jump) ────────────────────┐│
//! ││[12:30] the rust book · chapter 4            ││
//! │└─────────────────────────────────────────────┘│
//! └───────────────────────────────────────────────┘
//! ```

use crate::{
    app::action::Action,
    app::context::AppContext,
    ui::component_traits::{Component, HandleFocus},
};
use crossterm::event::KeyCode;
use ratatui::{Frame, layout::Rect, widgets::ListState};
use std::sync::Arc;
use tgrs_core::model::MessageEntry;
use tokio::sync::mpsc::UnboundedSender;

/// Search overlay: server-side chat message search. Query input + results list; Enter on result jumps.
pub struct SearchOverlay {
    app_context: Arc<AppContext>,
    name: String,
    action_tx: Option<UnboundedSender<Action>>,
    focused: bool,
    visible: bool,
    /// Current query string (user types here).
    query: String,
    /// Search results from TDLib.
    results: Vec<MessageEntry>,
    list_state: ListState,
}

impl SearchOverlay {
    /// The search overlay, hidden, reading `app_context`.
    pub fn new(app_context: Arc<AppContext>) -> Self {
        SearchOverlay {
            app_context,
            name: "".to_string(),
            action_tx: None,
            focused: false,
            visible: false,
            query: String::new(),
            results: Vec::new(),
            list_state: ListState::default(),
        }
    }

    /// Sets the name it is known by in logs.
    pub fn with_name(mut self, name: impl AsRef<str>) -> Self {
        self.name = name.as_ref().to_string();
        self
    }

    /// Shows it, with nothing selected.
    pub fn show(&mut self) {
        self.visible = true;
        self.query.clear();
        self.results.clear();
        self.list_state.select(None);
    }

    /// Hides it.
    pub fn hide(&mut self) {
        self.visible = false;
    }

    /// Whether it shows.
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    fn submit_search(&self) {
        if self.query.is_empty() {
            if let Some(tx) = self.action_tx.as_ref() {
                let _ = tx.send(Action::StatusMessage("Search query is empty.".into()));
            }
            return;
        }
        if let Some(tx) = self.action_tx.as_ref() {
            let _ = tx.send(Action::StatusMessage(format!("Searching: {}", self.query)));
            let _ = tx.send(Action::SearchChatMessages(self.query.clone()));
        }
    }

    fn select_previous(&mut self) {
        let len = self.results.len();
        if len == 0 {
            return;
        }
        let i = match self.list_state.selected() {
            None => len.saturating_sub(1),
            Some(i) => i.saturating_sub(1),
        };
        self.list_state.select(Some(i));
    }

    fn select_next(&mut self) {
        let len = self.results.len();
        if len == 0 {
            return;
        }
        let i = match self.list_state.selected() {
            None => 0,
            Some(i) => (i + 1).min(len.saturating_sub(1)),
        };
        self.list_state.select(Some(i));
    }

    fn confirm_selection(&mut self) {
        if let Some(selected) = self.list_state.selected()
            && let Some(entry) = self.results.get(selected)
        {
            let message_id = entry.id();
            if let Some(tx) = self.action_tx.as_ref() {
                let _ = tx.send(Action::JumpToMessage(message_id));
                let _ = tx.send(Action::CloseSearchOverlay);
            }
        }
    }
}

impl HandleFocus for SearchOverlay {
    fn focus(&mut self) {
        self.focused = true;
    }
    fn unfocus(&mut self) {
        self.focused = false;
    }
}

impl Component for SearchOverlay {
    fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> std::io::Result<()> {
        self.action_tx = Some(tx);
        Ok(())
    }

    fn update(&mut self, action: Action) {
        match action {
            Action::ShowSearchOverlay => self.show(),
            Action::CloseSearchOverlay => self.hide(),
            Action::SearchOverlaySubmit => {
                // Enter when no results: submit search query
                if self.results.is_empty() {
                    self.submit_search();
                } else {
                    // Enter when results exist: confirm selection and jump
                    self.confirm_selection();
                }
            }
            Action::SearchOverlayConfirm => {
                self.confirm_selection();
            }
            Action::SearchResults(entries) => {
                self.results = entries;
                self.list_state.select(if self.results.is_empty() {
                    None
                } else {
                    Some(0)
                });
            }
            Action::Key(key_code, _modifiers) => {
                if !self.visible || !self.focused {
                    return;
                }
                match key_code {
                    KeyCode::Up => self.select_previous(),
                    KeyCode::Down => self.select_next(),
                    // Handle Enter directly so search works even if keymap routing misses it.
                    // (E.g. custom keymaps that don't include enter, or keymap lookup path not taken.)
                    KeyCode::Enter => {
                        if self.results.is_empty() {
                            self.submit_search();
                        } else {
                            self.confirm_selection();
                        }
                    }
                    KeyCode::Backspace => {
                        self.query.pop();
                    }
                    KeyCode::Char(c) => {
                        self.query.push(c);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, frame: &mut Frame<'_>, area: Rect) -> std::io::Result<()> {
        if let Some(vm) = view_model::build(self) {
            view::draw(
                frame,
                area,
                self.app_context.theme(),
                &vm,
                &mut self.list_state,
            );
        }
        Ok(())
    }
}

pub mod view;
pub mod view_model;
