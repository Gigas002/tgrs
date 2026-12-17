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
use crate::screens::chat_actions::{chat_command_action, move_pinned_action};
use crate::ui::component_name::ComponentName;
use crate::ui::component_name::ComponentName::Prompt;
use crate::ui::component_traits::{Component, HandleFocus};
use crate::widgets::list_row;
use crossterm::event::{KeyCode, MouseButton, MouseEventKind};
use nucleo_matcher::{Matcher, Utf32Str};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::widgets::ListState;
use std::sync::Arc;
use tgrs_core::model::{ChatFolderFilter, ChatKind, ChatListEntry, TdChatList};
use tgrs_ratatui_ui::atoms::pane;
use tokio::sync::mpsc::UnboundedSender;

/// Opens `chat`, from the chat list or the archived chats: its messages are
/// loaded and the prompt focused, or for a forum the topic list. An already
/// open chat is kept as it is.
pub(crate) fn open_chat(app_context: &AppContext, chat: &ChatListEntry) {
    let store = app_context.store();
    let action_tx = app_context.action_tx();
    let open_id = store.open_chat_id().as_i64();
    tracing::info!(
        open_id,
        selected_chat_id = chat.chat_id,
        "open_chat: comparing open vs selected chat"
    );
    let is_forum = store.is_forum(chat.chat_id);
    // A forum's messages are in its topics: pick one first
    let next_pane = if is_forum {
        ComponentName::TopicList
    } else {
        Prompt
    };
    if open_id == chat.chat_id {
        // Same chat already open: don't clear/reload (avoids wiping messages on re-confirm).
        let _ = action_tx.send(Action::FocusComponent(next_pane));
        let _ = action_tx.send(Action::LoadPinnedMessages);
        let _ = action_tx.send(Action::ViewAllMessages);
        return;
    }
    let user = chat.user_id.and_then(|id| store.users().get(&id).cloned());
    store.set_open_chat_user(user);
    store.set_open_chat_id_i64(chat.chat_id);
    store.set_open_chat_is_forum(is_forum);
    store.set_open_topic_id(None);
    store.set_open_chat_topics(Vec::new());
    store.clear_open_chat_messages();
    store.set_open_chat_pinned(Vec::new());
    store.set_jump_target_message_id_i64(0);
    if is_forum {
        let _ = action_tx.send(Action::LoadForumTopics);
        let _ = action_tx.send(Action::FocusComponent(next_pane));
        return;
    }
    let _ = action_tx.send(Action::FocusComponent(Prompt));
    // Start loading chat history immediately (same handle_app_actions run).
    let _ = action_tx.send(Action::GetChatHistory);
    let _ = action_tx.send(Action::LoadPinnedMessages);
    // Mark all unread messages as read
    let _ = action_tx.send(Action::ViewAllMessages);
}

/// `ChatListWindow` is a struct that represents a window for displaying a list
/// of chat items. It is responsible for managing the layout and rendering of
/// the chat list.
pub struct ChatListWindow {
    /// The application context.
    app_context: Arc<AppContext>,
    /// The name of the `ChatListWindow`.
    name: String,
    /// An unbounded sender that send action for processing.
    command_tx: Option<UnboundedSender<Action>>,
    /// Visible chat list (filtered/sorted). Updated in update(); draw() only renders this.
    visible_chats: Vec<ChatListEntry>,
    /// The state of the list.
    chat_list_state: ListState,
    /// Indicates whether the `ChatListWindow` is focused or not.
    focused: bool,
    /// String used to sort chats.
    sort_string: Option<String>,
    /// Search input string for filtering chats.
    search_input: String,
    /// Whether search mode is active.
    search_mode: bool,
    /// Active Telegram folder filter (`All`, `Unread`, `Personal`, `Groups`, `Channels`, `Archived`).
    pub(crate) active_folder: ChatFolderFilter,
    /// Where the rows were drawn last (for click-to-select item when focused).
    last_list_area: Option<Rect>,
    /// First visible item index after last draw (from ListState offset; used for click-to-item).
    last_list_offset: Option<usize>,
}
/// Implementation of the `ChatListWindow` struct.
impl ChatListWindow {
    /// Create a new instance of the `ChatListWindow` struct.
    ///
    /// # Arguments
    /// * `app_context` - An Arc wrapped AppContext struct.
    ///
    /// # Returns
    /// * `Self` - The new instance of the `ChatListWindow` struct.
    pub fn new(app_context: Arc<AppContext>) -> Self {
        let name = "".to_string();
        let command_tx = None;
        let visible_chats = vec![];
        let chat_list_state = ListState::default();
        let focused = false;
        let sort_string = None;

        ChatListWindow {
            app_context,
            name,
            command_tx,
            visible_chats,
            chat_list_state,
            focused,
            sort_string,
            search_input: String::new(),
            search_mode: false,
            active_folder: ChatFolderFilter::All,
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
    /// Select the next chat item in the list.
    fn next(&mut self) {
        let i = match self.chat_list_state.selected() {
            Some(i) => {
                if i == self.visible_chats.len() / 2 {
                    let _ = self
                        .app_context
                        .action_tx()
                        .send(Action::LoadChats(TdChatList::Main, 20));
                }

                if i >= self.visible_chats.len() - 1 {
                    i
                } else {
                    i + 1
                }
            }
            None => 0,
        };
        self.chat_list_state.select(Some(i));
    }
    /// Select the previous chat item in the list.
    fn previous(&mut self) {
        let i = match self.chat_list_state.selected() {
            Some(i) => {
                if i == 0 {
                    0
                } else {
                    i - 1
                }
            }
            None => 0,
        };
        self.chat_list_state.select(Some(i));
    }
    /// Unselect the chat item in the list.
    fn unselect(&mut self) {
        self.chat_list_state.select(None);
    }
    /// Confirm the selection of the chat item in the list: the archive row
    /// shows the archived chats, any other opens its chat.
    fn confirm_selection(&mut self) {
        let Some(chat) = self
            .chat_list_state
            .selected()
            .and_then(|i| self.visible_chats.get(i))
        else {
            return;
        };
        let action_tx = self.app_context.action_tx();
        if chat.kind == ChatKind::Archive {
            let _ = action_tx.send(Action::FocusComponent(ComponentName::ArchiveList));
            return;
        }
        // Only open a different chat when ChatList has focus (avoids clearing
        // if ChatListOpen was forwarded while user had Chat or Prompt focused).
        let open_id = self.app_context.store().open_chat_id().as_i64();
        if open_id != chat.chat_id
            && self.app_context.focused_component() != Some(ComponentName::ChatList)
        {
            return;
        }
        // Left the archive for a chat outside it
        let _ = action_tx.send(Action::CloseArchiveList);
        open_chat(&self.app_context, chat);
    }

    /// Runs `action` (the chat actions menu or one of its commands, or the
    /// profile) on the selected chat.
    fn act_on_selected(&self, action: &Action) {
        let action_tx = self.app_context.action_tx();
        let chat = self
            .chat_list_state
            .selected()
            .and_then(|i| self.visible_chats.get(i));
        let chat_id = match chat {
            Some(chat) if chat.kind != ChatKind::Archive => chat.chat_id,
            Some(_) => {
                let _ = action_tx.send(Action::StatusMessage(
                    "Open the archive to act on its chats.".into(),
                ));
                return;
            }
            None => return,
        };
        let _ = action_tx.send(match action {
            Action::SelectedChat(command) => chat_command_action(*command, chat_id),
            Action::ShowProfile => Action::ShowProfileFor(chat_id),
            _ => Action::ShowChatActionsFor(chat_id, None),
        });
    }

    /// Moves the selected chat up or down among the pinned chats; the
    /// selection goes along.
    fn move_selected_pinned(&mut self, up: bool) {
        let Some(index) = self.chat_list_state.selected() else {
            return;
        };
        let chat_id = match self.visible_chats.get(index) {
            Some(chat) if chat.kind != ChatKind::Archive => chat.chat_id,
            _ => return,
        };
        let action = move_pinned_action(self.app_context.store(), chat_id, up);
        // A search orders the chats its own way
        let searching = self.sort_string.as_ref().is_some_and(|s| !s.is_empty());
        if matches!(action, Action::SetPinnedChats(..)) && !searching {
            let moved = if up { index - 1 } else { index + 1 };
            self.chat_list_state.select(Some(moved));
        }
        let _ = self.app_context.action_tx().send(action);
    }

    /// Sets the string used to order the entries of the chat list.
    fn sort(&mut self, s: String) {
        self.sort_string = Some(s);
    }

    /// Unsets the string used to order the entries of the chat list.
    fn default_sort(&mut self) {
        self.sort_string = None;
    }

    /// Sync list selection to the currently open chat (by chat_id). Uses visible_chats so logic and UI match.
    /// If open_chat_id is not in visible_chats (e.g. during TDLib update flurry), clear selection
    /// so we don't confirm a wrong chat at a stale index.
    fn sync_selection_to_open_chat(&mut self) {
        let open_id: i64 = self.app_context.store().open_chat_id().as_i64();
        // The archive row has no chat id
        let row = self
            .visible_chats
            .iter()
            .position(|c| c.kind != ChatKind::Archive && c.chat_id == open_id);
        match row {
            Some(idx) => self.chat_list_state.select(Some(idx)),
            None => {
                tracing::info!(
                    open_id,
                    visible_len = self.visible_chats.len(),
                    "sync_selection_to_open_chat: open_chat_id not in visible_chats, clearing selection"
                );
                self.chat_list_state.select(None);
            }
        }
    }

    /// Rebuild visible_chats from get_chats_index() with current filter/sort; then sync selection.
    /// Call from update() so draw() and confirm_selection() see the same list (no race with draw() re-sort).
    ///
    /// # Arguments
    /// * `preserve_selection` - If true, preserve the current selection index (clamp if needed) instead of syncing to open chat.
    fn rebuild_visible_chats(&mut self) {
        self.rebuild_visible_chats_with_preserve_selection(false);
    }

    /// Rebuild visible_chats with option to preserve selection.
    fn rebuild_visible_chats_with_preserve_selection(&mut self, preserve_selection: bool) {
        let current_selection = self.chat_list_state.selected();
        let store = self.app_context.store();
        let mut items: Vec<ChatListEntry> = match self.active_folder {
            ChatFolderFilter::All => {
                // The archive sits on top of the chats, like in Telegram
                let mut all: Vec<ChatListEntry> = store.archive_entry().into_iter().collect();
                all.extend(store.chat_list());
                all
            }
            ChatFolderFilter::Archived => store.archived_chat_list(),
            folder => store
                .chat_list()
                .into_iter()
                .filter(|c| folder.matches(c))
                .collect(),
        };
        if let Some(s) = self.sort_string.as_ref()
            && !s.is_empty()
        {
            let mut config = nucleo_matcher::Config::DEFAULT;
            config.prefer_prefix = true;
            let mut matcher = Matcher::new(config);
            let search_chars: Vec<char> = s.chars().collect();
            let mut name_chars = Vec::new();
            let mut indices = Vec::new();
            // Scored once each; the chats that don't match are left out
            let mut scored: Vec<(u16, ChatListEntry)> = items
                .into_iter()
                .filter_map(|chat| {
                    name_chars.clear();
                    name_chars.extend(chat.chat_name.chars());
                    indices.clear();
                    matcher
                        .fuzzy_indices(
                            Utf32Str::Unicode(&name_chars),
                            Utf32Str::Unicode(&search_chars),
                            &mut indices,
                        )
                        .map(|score| (score, chat))
                })
                .collect();
            // Best first; equal scores keep the chat list's order (recent first)
            scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
            items = scored.into_iter().map(|(_, chat)| chat).collect();
        }
        self.visible_chats = items;

        if preserve_selection {
            // Preserve current selection index, clamping if needed
            if let Some(idx) = current_selection {
                let clamped_idx = idx.min(self.visible_chats.len().saturating_sub(1));
                self.chat_list_state
                    .select(if self.visible_chats.is_empty() {
                        None
                    } else {
                        Some(clamped_idx)
                    });
            }
        } else {
            // Sync selection to currently open chat
            self.sync_selection_to_open_chat();
        }
    }

    /// Cycles `active_folder` forward (`delta = 1`) or backward (`delta = -1`).
    fn step_folder(&mut self, delta: isize) {
        let all = ChatFolderFilter::ALL;
        let cur = all
            .iter()
            .position(|f| *f == self.active_folder)
            .unwrap_or(0) as isize;
        let next = (cur + delta).rem_euclid(all.len() as isize) as usize;
        self.active_folder = all[next];
        self.rebuild_visible_chats_with_preserve_selection(false);
        if let Some(tx) = self.command_tx.as_ref() {
            let _ = tx.send(Action::StatusMessage(format!(
                "Folder: {} ([ / ] to switch)",
                self.active_folder.label()
            )));
        }
    }

    /// Enter search mode.
    fn start_search(&mut self) {
        self.search_mode = true;
        self.app_context.set_typing(true);
        self.search_input.clear();
    }

    /// Exit search mode.
    fn stop_search(&mut self) {
        self.search_mode = false;
        self.app_context.set_typing(false);
        self.search_input.clear();
        self.default_sort();
    }

    /// Handle character input in search mode.
    fn handle_search_char(&mut self, c: char) {
        self.search_input.push(c);
        self.sort(self.search_input.clone());
        self.rebuild_visible_chats();
    }

    /// Handle backspace in search mode.
    fn handle_search_backspace(&mut self) {
        self.search_input.pop();
        if self.search_input.is_empty() {
            self.default_sort();
        } else {
            self.sort(self.search_input.clone());
        }
        self.rebuild_visible_chats();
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
            Action::ChatListNext => {
                // Allow navigation in and out of search mode (arrow keys move list selection)
                self.next();
            }
            Action::ChatListPrevious => {
                // Allow navigation in and out of search mode (arrow keys move list selection)
                self.previous();
            }
            Action::ChatListUnselect => {
                if self.search_mode {
                    self.stop_search();
                } else {
                    self.unselect();
                }
            }
            Action::ChatListOpen => {
                // Open selected chat; in search mode also exit search after opening
                self.confirm_selection();
                if self.search_mode {
                    self.stop_search();
                }
            }
            Action::ChatListSortWithString(s) => {
                self.sort(s);
                self.rebuild_visible_chats();
            }
            Action::ChatListRestoreSort => {
                self.default_sort();
                self.rebuild_visible_chats();
            }
            Action::ChatListSearch => self.start_search(),
            Action::MovePinnedChat(up) => self.move_selected_pinned(up),
            Action::ShowChatActions | Action::SelectedChat(_) | Action::ShowProfile => {
                self.act_on_selected(&action)
            }
            Action::LoadChats(..) => {
                // Preserve selection when loading more chats (user is scrolling)
                self.rebuild_visible_chats_with_preserve_selection(true);
            }
            Action::ChatHistoryAppended | Action::Resize(..) => {
                // During startup, TDLib can emit a large burst of chat updates (positions, last_message, unread, etc.).
                // Rebuilding the list is necessary, but re-syncing selection to the open chat on every burst makes the
                // chat list feel "stuck" (user can't navigate because selection gets overwritten).
                //
                // Preserve selection while the chat list is focused; otherwise keep syncing selection to open chat.
                self.rebuild_visible_chats_with_preserve_selection(self.focused);
            }
            Action::FocusComponent(ComponentName::ChatList) => {
                self.rebuild_visible_chats();
            }
            Action::Key(key_code, modifiers)
                if self.focused && !self.search_mode && !modifiers.control && !modifiers.alt =>
            {
                match key_code {
                    KeyCode::Char(']') => self.step_folder(1),
                    KeyCode::Char('[') => self.step_folder(-1),
                    _ => {}
                }
            }
            Action::Key(key_code, modifiers) if self.search_mode => {
                match key_code {
                    KeyCode::Char(c)
                        if !modifiers.control && !modifiers.alt && !modifiers.shift =>
                    {
                        self.handle_search_char(c);
                    }
                    KeyCode::Backspace => {
                        self.handle_search_backspace();
                    }
                    KeyCode::Enter => {
                        // Open selected chat and exit search mode
                        self.confirm_selection();
                        self.stop_search();
                    }
                    KeyCode::Esc => {
                        self.stop_search();
                    }
                    KeyCode::Down => {
                        // Allow arrow key navigation in search mode
                        self.next();
                    }
                    KeyCode::Up => {
                        // Allow arrow key navigation in search mode
                        self.previous();
                    }
                    KeyCode::Tab => {
                        // Allow tab navigation in search mode
                        self.next();
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, frame: &mut Frame<'_>, area: Rect) -> std::io::Result<()> {
        let app_context = Arc::clone(&self.app_context);
        let theme = app_context.theme();
        // Lazy init: populate visible_chats on first draw when data is available (initial LoadChats
        // may run before TDLib has delivered chat list updates).
        if self.visible_chats.is_empty() {
            self.rebuild_visible_chats();
        }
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
