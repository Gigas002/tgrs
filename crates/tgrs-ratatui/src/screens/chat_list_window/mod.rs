//! The chat list pane: every chat, the archive first, with a search bar on top while
//! searching.
//!
//! ```text
//! ┌ Search chats ──────────────────┐
//! │rus_                            │
//! └────────────────────────────────┘
//! ┌ Chats ─────────────────────────┐
//! │                                │
//! │▸ 👥 Rust                  12:30│
//! │     Ferris: hello          @ 2 │
//! └────────────────────────────────┘
//! ```

use crate::app::action::Action;
use crate::app::context::AppContext;
use crate::screens::core_window::act_on_chat;
use crate::ui::component_name::ComponentName;
use crate::ui::component_traits::{Component, HandleFocus};
use crate::widgets::list_row;
use crossterm::event::{KeyCode, MouseButton, MouseEventKind};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::widgets::ListState;
use std::sync::Arc;
use tgrs_app::session::{Action as SessionAction, Input};
use tgrs_core::model::{ChatFolderFilter, ChatKind, ChatListEntry};
use tgrs_i18n::t;
use tgrs_ratatui_ui::atoms::pane;
use tokio::sync::mpsc::UnboundedSender;

/// Opens `chat_id`, from the chat list or the archived chats: its messages are loaded and
/// the prompt focused, or for a forum the topic list. A chat that is open already is kept
/// as it is.
pub(crate) fn open_chat(app_context: &AppContext, chat_id: i64) {
    let store = app_context.store();
    if store.open_chat_id_i64() == chat_id && store.is_forum(chat_id) {
        // Its topics are where its messages are
        let topics = Action::FocusComponent(ComponentName::TopicList);
        let _ = app_context.action_tx().send(topics);
        return;
    }
    app_context.act(SessionAction::OpenChat(chat_id));
}

/// The chat list pane.
pub struct ChatListWindow {
    /// The application context.
    app_context: Arc<AppContext>,
    /// The name of the `ChatListWindow`.
    name: String,
    /// An unbounded sender that send action for processing.
    command_tx: Option<UnboundedSender<Action>>,
    /// The rows: the session's chats, the archive on top.
    visible_chats: Vec<ChatListEntry>,
    /// The session's chat list these rows were made from.
    revision: Option<u64>,
    /// The open chat the selection last went to.
    synced_open: i64,
    /// The state of the list.
    chat_list_state: ListState,
    /// Indicates whether the `ChatListWindow` is focused or not.
    focused: bool,
    /// The search text.
    search_input: String,
    /// Whether search mode is active.
    search_mode: bool,
    /// Where the rows were drawn last (for click-to-select item when focused).
    last_list_area: Option<Rect>,
    /// First visible item index after last draw (from ListState offset; used for click-to-item).
    last_list_offset: Option<usize>,
}

impl ChatListWindow {
    /// The chat list, reading `app_context`.
    pub fn new(app_context: Arc<AppContext>) -> Self {
        ChatListWindow {
            app_context,
            name: String::new(),
            command_tx: None,
            visible_chats: Vec::new(),
            revision: None,
            synced_open: 0,
            chat_list_state: ListState::default(),
            focused: false,
            search_input: String::new(),
            search_mode: false,
            last_list_area: None,
            last_list_offset: None,
        }
    }
    /// Set the name of the `ChatListWindow`.
    ///
    /// # Arguments
    /// * `name` - The name of the `ChatListWindow`.
    ///
    /// # Returns
    /// * `Self` - The modified instance of the `ChatListWindow`.
    pub fn with_name(mut self, name: impl AsRef<str>) -> Self {
        self.name = name.as_ref().to_string();
        self
    }
    /// Moves the selection `step` chats, stopping at the ends; past the middle more chats
    /// are loaded.
    fn step(&mut self, step: isize) {
        self.sync();
        if self.visible_chats.is_empty() {
            return;
        }
        let last = self.visible_chats.len() - 1;
        let index = self
            .chat_list_state
            .selected()
            .map_or(0, |index| index.saturating_add_signed(step).min(last));
        self.chat_list_state.select(Some(index));
        if index >= self.visible_chats.len() / 2 {
            self.app_context.act(SessionAction::LoadMoreChats);
        }
    }

    /// The selected row.
    fn selected(&self) -> Option<&ChatListEntry> {
        self.visible_chats.get(self.chat_list_state.selected()?)
    }

    /// Opens the selected chat; the archive row shows the archived chats.
    fn confirm_selection(&mut self) {
        let Some((chat_id, kind)) = self.selected().map(|chat| (chat.chat_id, chat.kind)) else {
            return;
        };
        let action_tx = self.app_context.action_tx();
        if kind == ChatKind::Archive {
            let _ = action_tx.send(Action::FocusComponent(ComponentName::ArchiveList));
            return;
        }
        // Left the archive for a chat outside it
        let _ = action_tx.send(Action::CloseArchiveList);
        open_chat(&self.app_context, chat_id);
    }

    /// Does `action` (a chat command, the menu, the profile, a move) to the selected chat.
    fn act_on_selected(&self, action: &Action) {
        match self.selected() {
            Some(chat) if chat.kind == ChatKind::Archive => {
                let _ = self.app_context.action_tx().send(Action::StatusMessage(
                    t!("tui-chat-list-archive-first").into(),
                ));
            }
            Some(chat) => act_on_chat(&self.app_context, chat.chat_id, action),
            None => {}
        }
    }

    /// Reads the session's chats again when they changed. The selection stays on its chat;
    /// while another pane is focused it goes to the chat that opens.
    fn sync(&mut self) {
        let store = self.app_context.store();
        let open = store.open_chat_id_i64();
        let (chats, revision, archive) = {
            let session = self.app_context.session();
            let sidebar = &session.sidebar;
            if self.revision == Some(sidebar.revision) {
                (None, sidebar.revision, false)
            } else {
                // The archive sits on top of the chats, like in Telegram; it isn't searched
                let archive = sidebar.folder == ChatFolderFilter::All && sidebar.filter.is_empty();
                (Some(sidebar.chats.clone()), sidebar.revision, archive)
            }
        };
        if let Some(chats) = chats {
            let key = |chat: &ChatListEntry| (chat.kind == ChatKind::Archive, chat.chat_id);
            let selected = self.selected().map(key);
            let archive = store.archive_entry().filter(|_| archive);
            self.visible_chats = archive.into_iter().chain(chats).collect();
            self.revision = Some(revision);
            let kept = selected.and_then(|k| self.visible_chats.iter().position(|c| key(c) == k));
            self.chat_list_state.select(kept);
        }
        if self.search_mode {
            // The best match, to open with Enter
            if self.chat_list_state.selected().is_none() && !self.search_input.is_empty() {
                let first = (!self.visible_chats.is_empty()).then_some(0);
                self.chat_list_state.select(first);
            }
        } else if open != self.synced_open && !self.focused {
            self.select_open(open);
        }
    }

    /// Selects the open chat, if it's in the list.
    fn select_open(&mut self, open: i64) {
        let row = self
            .visible_chats
            .iter()
            .position(|c| c.kind != ChatKind::Archive && c.chat_id == open);
        self.chat_list_state.select(row);
        if row.is_some() {
            self.synced_open = open;
        }
    }

    /// Shows the folder `delta` tabs away.
    fn step_folder(&mut self, delta: isize) {
        self.app_context.act(SessionAction::StepFolder(delta));
        self.sync();
        let folder = self.app_context.session().sidebar.folder;
        if let Some(tx) = self.command_tx.as_ref() {
            let _ = tx.send(Action::StatusMessage(t!(
                "tui-chat-list-folder",
                folder = folder.label()
            )));
        }
    }

    /// Enter search mode.
    fn start_search(&mut self) {
        self.search_mode = true;
        self.app_context.set_typing(true);
        self.set_filter(String::new());
    }

    /// Exit search mode.
    fn stop_search(&mut self) {
        self.search_mode = false;
        self.app_context.set_typing(false);
        self.set_filter(String::new());
    }

    /// Searches for `text`; an empty one shows every chat.
    fn set_filter(&mut self, text: String) {
        self.search_input.clone_from(&text);
        // Another search starts at its best match
        if self.search_mode {
            self.chat_list_state.select(None);
        }
        self.app_context.act(SessionAction::SetChatFilter(text));
        self.sync();
    }
}

/// Implement the `HandleFocus` trait for the `ChatListWindow` struct.
/// This trait allows the `ChatListWindow` to be focused or unfocused.
impl HandleFocus for ChatListWindow {
    /// Set the `focused` flag for the `ChatListWindow`.
    fn focus(&mut self) {
        self.focused = true;
    }
    /// Set the `focused` flag for the `ChatListWindow`.
    fn unfocus(&mut self) {
        self.focused = false;
    }
}

/// Implement the `Component` trait for the `ChatListWindow` struct.
impl Component for ChatListWindow {
    fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> std::io::Result<()> {
        self.command_tx = Some(tx.clone());
        Ok(())
    }

    fn handle_mouse_events(
        &mut self,
        mouse: crossterm::event::MouseEvent,
    ) -> std::io::Result<Option<Action>> {
        match mouse.kind {
            MouseEventKind::ScrollDown if self.focused => Ok(Some(Action::ChatListNext)),
            MouseEventKind::ScrollUp if self.focused => Ok(Some(Action::ChatListPrevious)),
            MouseEventKind::Down(MouseButton::Left) => {
                // When focused: single click on item opens that chat. When not focused: return None
                // (CoreWindow will focus chat list on first click; second click then opens).
                if !self.focused {
                    return Ok(None);
                }
                let Some(list_area) = self.last_list_area else {
                    return Ok(None);
                };
                // Use actual first visible item index from last draw (not inferred from selected).
                let offset = self.last_list_offset.unwrap_or(0);
                let item_index =
                    pane::item_at(list_area, mouse.column, mouse.row, offset, list_row::ROWS);
                if let Some(item_index) = item_index
                    && item_index < self.visible_chats.len()
                {
                    self.chat_list_state.select(Some(item_index));
                    return Ok(Some(Action::ChatListOpen));
                }
                Ok(None)
            }
            _ => Ok(None),
        }
    }

    fn update(&mut self, action: Action) {
        match action {
            Action::ChatListNext => self.step(1),
            Action::ChatListPrevious => self.step(-1),
            Action::ChatListUnselect => {
                if self.search_mode {
                    self.stop_search();
                } else {
                    self.chat_list_state.select(None);
                }
            }
            Action::ChatListOpen => {
                self.confirm_selection();
                if self.search_mode {
                    self.stop_search();
                }
            }
            Action::ChatListRestoreSort => self.stop_search(),
            Action::ChatListSearch => self.start_search(),
            Action::SetInput(Input::ChatFilter, text) => {
                self.search_mode &= !text.is_empty();
                self.app_context.set_typing(self.search_mode);
                self.search_input = text;
                self.sync();
            }
            Action::MovePinnedChat(_)
            | Action::ShowChatActions
            | Action::SelectedChat(_)
            | Action::ShowProfile => self.act_on_selected(&action),
            Action::SessionChanged => self.sync(),
            Action::Key(key_code, modifiers)
                if self.focused && !self.search_mode && !modifiers.control && !modifiers.alt =>
            {
                match key_code {
                    KeyCode::Char(']') => self.step_folder(1),
                    KeyCode::Char('[') => self.step_folder(-1),
                    _ => {}
                }
            }
            Action::Key(key_code, modifiers) if self.search_mode => match key_code {
                KeyCode::Char(c) if !modifiers.control && !modifiers.alt && !modifiers.shift => {
                    let mut text = self.search_input.clone();
                    text.push(c);
                    self.set_filter(text);
                }
                KeyCode::Backspace => {
                    let mut text = self.search_input.clone();
                    text.pop();
                    self.set_filter(text);
                }
                KeyCode::Enter => {
                    self.confirm_selection();
                    self.stop_search();
                }
                KeyCode::Esc => self.stop_search(),
                KeyCode::Down | KeyCode::Tab => self.step(1),
                KeyCode::Up => self.step(-1),
                _ => {}
            },
            _ => {}
        }
    }

    fn draw(&mut self, frame: &mut Frame<'_>, area: Rect) -> std::io::Result<()> {
        let app_context = Arc::clone(&self.app_context);
        let look = app_context.look();
        let theme = &look.theme;
        self.sync();
        // Only the rows the list can show from its offset (or the selection) are laid out
        let rows = view::rows_area(area, theme, self.search_mode);
        let reach = self
            .chat_list_state
            .offset()
            .max(self.chat_list_state.selected().unwrap_or(0))
            + usize::from(rows.height)
            + 1;
        let vm = view_model::build(self, reach);
        self.last_list_area = Some(view::draw(
            frame,
            area,
            theme,
            &vm,
            &mut self.chat_list_state,
        ));
        // Store first visible item index for click-to-item (List updates state.offset on render).
        self.last_list_offset = Some(self.chat_list_state.offset());
        Ok(())
    }
}

pub mod view;
pub mod view_model;

#[cfg(test)]
mod tests;
