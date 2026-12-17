//! Popup to forward messages: pick the chat to send them to, found by name,
//! and whether to keep the original author.
//!
//! ```text
//! ┌ Forward message ────────────────────────────────────┐
//! │ To: ru                                              │
//! │ [ ] without the original author                     │
//! │                                                     │
//! │ 👥 Rust                                             │
//! │ 👤 Rustacean                                        │
//! │                                                     │
//! │ enter forwards, tab toggles the author, esc closes  │
//! └─────────────────────────────────────────────────────┘
//! ```

use crate::{
    app::action::{Action, ForwardRequest},
    app::context::AppContext,
    ui::component_traits::{Component, HandleFocus},
    ui::text_input::TextInput,
};
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use nucleo_matcher::{Config, Matcher, Utf32Str};
use ratatui::{Frame, layout::Rect};
use std::{io, sync::Arc};
use tgrs_core::model::ChatListEntry;
use tokio::sync::mpsc::UnboundedSender;

/// Most chats shown at once.
const MAX_ROWS: usize = 12;
const HINT: &str = "enter forwards, tab toggles the author, esc closes";

/// The indices of `names` matching `query`, best first; all of them in
/// their order for an empty query.
pub fn matching(names: &[&str], query: &str) -> Vec<usize> {
    let query = query.trim();
    if query.is_empty() {
        return (0..names.len()).collect();
    }
    let mut config = Config::DEFAULT;
    config.prefer_prefix = true;
    let mut matcher = Matcher::new(config);
    let query: Vec<char> = query.chars().collect();
    let mut scored: Vec<(usize, u16)> = names
        .iter()
        .enumerate()
        .filter_map(|(index, name)| {
            let name: Vec<char> = name.chars().collect();
            matcher
                .fuzzy_indices(
                    Utf32Str::Unicode(&name),
                    Utf32Str::Unicode(&query),
                    &mut Vec::new(),
                )
                .map(|score| (index, score))
        })
        .collect();
    // Stable, so equally good matches keep the chat list order
    scored.sort_by_key(|(_, score)| std::cmp::Reverse(*score));
    scored.into_iter().map(|(index, _)| index).collect()
}

/// The forward popup.
pub struct Forward {
    app_context: Arc<AppContext>,
    name: String,
    action_tx: Option<UnboundedSender<Action>>,
    focused: bool,
    visible: bool,
    from_chat_id: i64,
    message_ids: Vec<i64>,
    input: TextInput,
    /// The chats you can forward to: the chat list, then the archive.
    chats: Vec<ChatListEntry>,
    /// Indices into `chats` of those matching the input, best first.
    shown: Vec<usize>,
    selected: usize,
    /// Forward as copies, without the original author.
    send_copy: bool,
    /// Popup bounds, first list row and first shown chat from the most
    /// recent draw.
    last_popup: Option<(Rect, u16, usize)>,
}

impl Forward {
    /// The forward popup, closed, reading `app_context`.
    pub fn new(app_context: Arc<AppContext>) -> Self {
        Forward {
            app_context,
            name: String::new(),
            action_tx: None,
            focused: false,
            visible: false,
            from_chat_id: 0,
            message_ids: Vec::new(),
            input: TextInput::default(),
            chats: Vec::new(),
            shown: Vec::new(),
            selected: 0,
            send_copy: false,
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

    fn show(&mut self, from_chat_id: i64, message_ids: Vec<i64>) {
        let mut chats = self.app_context.store().chat_list();
        chats.extend(self.app_context.store().archived_chat_list());
        self.set_chats(chats);
        self.from_chat_id = from_chat_id;
        self.message_ids = message_ids;
        self.send_copy = false;
        self.visible = true;
    }

    fn set_chats(&mut self, chats: Vec<ChatListEntry>) {
        self.chats = chats;
        self.input.clear();
        self.refilter();
    }

    fn refilter(&mut self) {
        let names: Vec<&str> = self.chats.iter().map(|c| c.chat_name.as_str()).collect();
        self.shown = matching(&names, self.input.text());
        self.selected = 0;
    }

    fn move_selection(&mut self, forward: bool) {
        let len = self.shown.len();
        if len > 0 {
            self.selected = if forward {
                (self.selected + 1) % len
            } else {
                (self.selected + len - 1) % len
            };
        }
    }

    fn selected_chat(&self) -> Option<&ChatListEntry> {
        self.shown
            .get(self.selected)
            .and_then(|index| self.chats.get(*index))
    }

    fn confirm(&mut self) {
        let Some(chat) = self.selected_chat() else {
            return;
        };
        let request = ForwardRequest {
            to_chat_id: chat.chat_id,
            to_chat_name: chat.chat_name.clone(),
            from_chat_id: self.from_chat_id,
            message_ids: self.message_ids.clone(),
            send_copy: self.send_copy,
        };
        self.send(Action::HideForward);
        self.send(Action::ForwardMessages(request));
    }

    #[cfg(test)]
    fn shown_names(&self) -> Vec<&str> {
        self.shown
            .iter()
            .map(|index| self.chats[*index].chat_name.as_str())
            .collect()
    }
}

impl HandleFocus for Forward {
    fn focus(&mut self) {
        self.focused = true;
    }

    fn unfocus(&mut self) {
        self.focused = false;
    }
}

impl Component for Forward {
    fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> io::Result<()> {
        self.action_tx = Some(tx);
        Ok(())
    }

    fn update(&mut self, action: Action) {
        match action {
            Action::ShowForward(from_chat_id, message_ids) => self.show(from_chat_id, message_ids),
            Action::HideForward => {
                self.visible = false;
                self.chats.clear();
                self.shown.clear();
            }
            Action::ForwardNext => self.move_selection(true),
            Action::ForwardPrevious => self.move_selection(false),
            Action::ForwardToggleCopy => self.send_copy = !self.send_copy,
            Action::ForwardConfirm => self.confirm(),
            Action::Key(key, modifiers) if self.visible => {
                if self.input.handle_key(key, modifiers) {
                    self.refilter();
                }
            }
            Action::Paste(text) if self.visible => {
                self.input.insert(&text);
                self.refilter();
            }
            _ => {}
        }
    }

    fn handle_mouse_events(&mut self, mouse: MouseEvent) -> io::Result<Option<Action>> {
        let Some((popup, list_y, offset)) = self.last_popup else {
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
                    return Ok(Some(Action::HideForward));
                }
                if mouse.row >= list_y {
                    let index = offset + usize::from(mouse.row - list_y);
                    if index < self.shown.len().min(offset + MAX_ROWS) {
                        self.selected = index;
                    }
                }
            }
            _ => {}
        }
        Ok(None)
    }

    fn draw(&mut self, frame: &mut Frame<'_>, area: Rect) -> io::Result<()> {
        if let Some(vm) = view_model::build(self) {
            let (popup, list_y) = view::draw(frame, area, self.app_context.theme(), &vm);
            self.last_popup = Some((popup, list_y, vm.offset));
        }
        Ok(())
    }
}

pub mod view;
pub mod view_model;

#[cfg(test)]
mod tests;
