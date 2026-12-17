//! The chat pane: the open chat's messages, newest at the bottom, with the pinned strip on
//! top and image previews under media messages.
//!
//! ```text
//! ┌ 👤 Ferris · online ─────────────────────┐
//! │📌 Pinned  Shift+Tab to browse            │
//! │the latest pinned message                 │
//! │──────────── 2026-12-06 ────────────      │
//! │  Ferris 12:30                            │
//! │  hello there                             │
//! └──────────────────────────────────────────┘
//! ```

use crate::{
    app::action::{Action, MessageCommand, PickerKind},
    app::context::AppContext,
    ui::component_name::ComponentName,
    ui::component_traits::{Component, HandleFocus},
};
use arboard::Clipboard;
use crossterm::event::{KeyCode, MouseEventKind};
use ratatui::{layout::Rect, widgets::ListState};
use std::collections::HashSet;
use std::sync::Arc;
use tgrs_core::model::{MessageEntry, TdMessageReplyTo};
use tokio::sync::mpsc::UnboundedSender;

/// `ChatWindow` is a struct that represents a window for displaying a chat.
/// It is responsible for managing the layout and rendering of the chat window.
pub struct ChatWindow {
    /// The application context.
    app_context: Arc<AppContext>,
    /// The name of the `ChatWindow`.
    name: String,
    /// An unbounded sender that send action for processing.
    action_tx: Option<UnboundedSender<Action>>,
    /// A list of message items to be displayed in the `ChatWindow`.
    message_list: Vec<MessageEntry>,
    /// The state of the list.
    message_list_state: ListState,
    /// Indicates whether the `ChatWindow` is focused or not.
    focused: bool,
    /// When true, next draw will select the newest message (Alt+C restore order).
    request_jump_to_latest: bool,
    /// Multi-selected message IDs (`v` to toggle, `Esc` to clear) for bulk Copy/Forward/Delete.
    pub(crate) selected_messages: HashSet<i64>,
    /// Last open chat ID observed, to clear multi-selection on chat switch.
    last_open_chat_id: i64,
    /// Image previews shown under media messages.
    #[cfg(feature = "media-preview")]
    previews: crate::ui::preview::ChatPreviews,
}

/// A message's preview in the list: its message id, image, and the row in its
/// item where the preview starts.
#[cfg(feature = "media-preview")]
type PreviewSlot = Option<(i64, tgrs_core::model::MediaFile, u16)>;
/// Implementation of the `ChatWindow` struct.
impl ChatWindow {
    /// Create a new instance of the `ChatWindow` struct.
    ///
    /// # Arguments
    /// * `app_context` - An Arc wrapped AppContext struct.
    ///
    /// # Returns
    /// * `Self` - The new instance of the `ChatWindow` struct.
    pub fn new(app_context: Arc<AppContext>) -> Self {
        let name = "".to_string();
        let action_tx = None;
        let message_list = vec![];
        let message_list_state = ListState::default();
        let focused = false;
        ChatWindow {
            app_context,
            name,
            action_tx,
            message_list,
            message_list_state,
            focused,
            request_jump_to_latest: false,
            selected_messages: HashSet::new(),
            last_open_chat_id: 0,
            #[cfg(feature = "media-preview")]
            previews: Default::default(),
        }
    }
    /// Set the name of the `ChatWindow`.
    ///
    /// # Arguments
    /// * `name` - The name of the `ChatWindow`.
    ///
    /// # Returns
    /// * `Self` - The modified instance of the `ChatWindow`.
    pub fn with_name(mut self, name: impl AsRef<str>) -> Self {
        self.name = name.as_ref().to_string();
        self
    }

    /// Build message_list from data layer (read-only API). Uses a single-lock snapshot to avoid
    /// TOCTOU: another thread clearing the store between ordered_message_ids() and get_message().
    fn refresh_message_list_from_store(&mut self) {
        let open_id = self.app_context.store().open_chat_id().as_i64();
        if open_id != self.last_open_chat_id {
            self.selected_messages.clear();
            self.last_open_chat_id = open_id;
        }
        self.message_list = self.app_context.store().ordered_messages_snapshot();
    }

    /// Select the next message item in the list (down = towards newer messages).
    fn next(&mut self) {
        let len = self.message_list.len();
        // Load more history when near top of loaded range (and not already loading)
        if len > 0 && !self.app_context.store().is_history_loading() {
            let oldest = self.app_context.store().oldest_message_id();
            let selected_id = self
                .message_list_state
                .selected()
                .and_then(|i| self.message_list.get(i).map(|m| m.id()));
            let near_top = match (oldest, selected_id) {
                (Some(old), Some(sel)) => sel == old,
                (_, Some(_)) => self.message_list_state.selected() == Some(0),
                _ => false,
            };
            if near_top {
                let _ = self.app_context.action_tx().send(Action::GetChatHistory);
            }
        }

        // Handle empty list: unselect and return early
        if len == 0 {
            self.message_list_state.select(None);
            return;
        }

        // Bounds check: saturating_sub prevents going below 0 when already at oldest message (index 0).
        // If no selection, start at index 0 (oldest message).
        // Without these checks, scrolling past the ends could cause panics or invalid indices.
        let i = self
            .message_list_state
            .selected()
            .map(|i| i.saturating_sub(1))
            .unwrap_or(0);
        self.message_list_state.select(Some(i));
    }

    /// Select the previous message item in the list (up = towards older messages).
    fn previous(&mut self) {
        let len = self.message_list.len();
        // Load newer messages when near bottom (so user can scroll forward in time)
        if len > 0 && !self.app_context.store().is_history_loading() {
            let newest = self.app_context.store().newest_message_id();
            let selected_id = self
                .message_list_state
                .selected()
                .and_then(|i| self.message_list.get(i).map(|m| m.id()));
            let near_bottom = match (newest, selected_id) {
                (Some(new), Some(sel)) => sel == new,
                (_, Some(_)) => self.message_list_state.selected() == Some(len.saturating_sub(1)),
                _ => false,
            };
            if near_bottom {
                let _ = self
                    .app_context
                    .action_tx()
                    .send(Action::GetChatHistoryNewer);
            }
        }

        // Handle empty list: unselect and return early
        if len == 0 {
            self.message_list_state.select(None);
            return;
        }

        // Bounds check: min(max_idx) prevents going above len-1 when already at newest message (index len-1).
        // If no selection, start at index 0 (oldest message).
        // Without these checks, scrolling past the ends could cause panics or invalid indices.
        let max_idx = len.saturating_sub(1);
        let i = self
            .message_list_state
            .selected()
            .map(|i| (i + 1).min(max_idx))
            .unwrap_or(0);
        self.message_list_state.select(Some(i));
    }

    /// Unselect the message item in the list.
    fn unselect(&mut self) {
        self.message_list_state.select(None);
    }

    /// The id of the selected message.
    fn selected_message_id(&self) -> Option<i64> {
        self.message_list_state
            .selected()
            .and_then(|i| self.message_list.get(i))
            .map(MessageEntry::id)
    }

    /// A message of the open chat, loaded or not (e.g. a pinned one).
    fn message(&self, message_id: i64) -> Option<MessageEntry> {
        self.message_list
            .iter()
            .find(|m| m.id() == message_id)
            .cloned()
            .or_else(|| self.app_context.store().get_message(message_id))
    }

    fn send(&self, action: Action) {
        if let Some(tx) = self.action_tx.as_ref() {
            let _ = tx.send(action);
        }
    }

    /// Runs `command` on the selected message.
    fn run_on_selected(&mut self, command: MessageCommand) {
        if !self.selected_messages.is_empty()
            && matches!(
                command,
                MessageCommand::Copy
                    | MessageCommand::Forward
                    | MessageCommand::DeleteForMe
                    | MessageCommand::DeleteForEveryone
            )
        {
            self.run_bulk_command(command);
            return;
        }
        match self.selected_message_id() {
            Some(message_id) => self.run_command(command, message_id),
            None => self.send(Action::StatusMessage("Select a message first.".into())),
        }
    }

    /// Toggles the highlighted message in `selected_messages` for multi-select bulk actions.
    fn toggle_multi_select(&mut self) {
        let Some(mid) = self.selected_message_id() else {
            return;
        };
        if !self.selected_messages.remove(&mid) {
            self.selected_messages.insert(mid);
        }
        let n = self.selected_messages.len();
        if n == 0 {
            self.send(Action::StatusMessage("Selection cleared".into()));
        } else {
            self.send(Action::StatusMessage(format!(
                "{n} selected · f forward · y copy · d delete · Esc clear"
            )));
        }
    }

    /// Executes Copy, Forward, or Delete across all multi-selected messages.
    fn run_bulk_command(&mut self, command: MessageCommand) {
        let mut entries: Vec<MessageEntry> = self
            .message_list
            .iter()
            .filter(|m| self.selected_messages.contains(&m.id()))
            .cloned()
            .collect();
        entries.sort_by_key(MessageEntry::id);
        if entries.is_empty() {
            self.selected_messages.clear();
            return;
        }
        let store = self.app_context.store();
        match command {
            MessageCommand::Copy => {
                let text = if entries.len() == 1 {
                    entries[0].message_content_to_string()
                } else {
                    entries
                        .iter()
                        .map(|m| {
                            let author = store
                                .sender_name(m.sender())
                                .unwrap_or_else(|| "Unknown".to_owned());
                            format!("{author}: {}", m.message_content_to_string())
                        })
                        .collect::<Vec<_>>()
                        .join("\n")
                };
                let count = entries.len();
                match Clipboard::new().and_then(|mut cb| cb.set_text(&text)) {
                    Ok(()) => self.send(Action::StatusMessage(format!("Yanked {count} messages"))),
                    Err(e) => self.send(Action::StatusMessage(format!("Can't copy messages: {e}"))),
                }
                self.selected_messages.clear();
            }
            MessageCommand::Forward => {
                let ids: Vec<i64> = entries
                    .iter()
                    .filter(|m| m.can_be_forwarded())
                    .map(MessageEntry::id)
                    .collect();
                if ids.is_empty() {
                    self.send(Action::StatusMessage(
                        "None of the selected messages can be forwarded.".into(),
                    ));
                } else {
                    let chat_id = store.open_chat_id().as_i64();
                    self.send(Action::ShowForward(chat_id, ids));
                }
                self.selected_messages.clear();
            }
            MessageCommand::DeleteForMe | MessageCommand::DeleteForEveryone => {
                let revoke = matches!(command, MessageCommand::DeleteForEveryone);
                let me = store.me();
                let ids: Vec<i64> = entries
                    .iter()
                    .filter(|m| m.sender_id() == me)
                    .map(MessageEntry::id)
                    .collect();
                if ids.is_empty() {
                    self.send(Action::StatusMessage(
                        "Only your own messages can be deleted.".into(),
                    ));
                } else {
                    self.send(Action::DeleteMessages(ids.clone(), revoke));
                    for id in ids {
                        store.delete_message(id);
                    }
                }
                self.selected_messages.clear();
            }
            _ => {}
        }
    }

    fn run_command(&mut self, command: MessageCommand, message_id: i64) {
        let Some(entry) = self.message(message_id) else {
            return;
        };
        match command {
            MessageCommand::Reply => self.reply(&entry),
            MessageCommand::Edit => {
                self.edit(&entry);
            }
            // Once the prompt has the message
            MessageCommand::EditInEditor => {
                if self.edit(&entry) {
                    self.send(Action::PromptOpenEditor);
                }
            }
            MessageCommand::Copy => self.copy(&entry),
            MessageCommand::DeleteForEveryone => self.delete(&entry, true),
            MessageCommand::DeleteForMe => self.delete(&entry, false),
            MessageCommand::OpenMedia if entry.media().is_some() => {
                self.send(Action::OpenMedia(message_id));
            }
            MessageCommand::DownloadMedia if entry.media().is_some() => {
                self.send(Action::DownloadMedia(message_id));
            }
            MessageCommand::OpenMedia | MessageCommand::DownloadMedia => {
                self.send(Action::StatusMessage("This message has no media.".into()));
            }
            MessageCommand::React => self.send(Action::LoadReactions(message_id)),
            MessageCommand::OpenLink => match entry.links().as_slice() {
                [] => self.send(Action::StatusMessage("This message has no links.".into())),
                [link] => self.send(Action::OpenUrl(link.clone())),
                links => self.send(Action::ShowPicker(PickerKind::Links(links.to_vec()))),
            },
            MessageCommand::GoToReply => match entry.reply_to() {
                Some(TdMessageReplyTo::Message(reply))
                    if reply.chat_id == self.app_context.store().open_chat_id().as_i64() =>
                {
                    self.send(Action::JumpToMessage(reply.message_id));
                }
                _ => self.send(Action::StatusMessage(
                    "This message isn't a reply in this chat.".into(),
                )),
            },
            MessageCommand::TogglePin => {
                self.send(Action::SetPinned(message_id, !entry.is_pinned()));
            }
            MessageCommand::CopyLink => self.send(Action::CopyMessageLink(message_id)),
            MessageCommand::Report if entry.sender_id() == self.app_context.store().me() => {
                self.send(Action::StatusMessage(
                    "You can't report your own message.".into(),
                ));
            }
            MessageCommand::Report => {
                let chat_id = self.app_context.store().open_chat_id().as_i64();
                self.send(Action::ShowReport(chat_id, vec![message_id]));
            }
            MessageCommand::Forward if !entry.can_be_forwarded() => {
                self.send(Action::StatusMessage(
                    "This chat doesn't allow forwarding its messages.".into(),
                ));
            }
            MessageCommand::Forward => {
                let chat_id = self.app_context.store().open_chat_id().as_i64();
                self.send(Action::ShowForward(chat_id, vec![message_id]));
            }
        }
    }

    /// Deletes one of our messages.
    ///
    /// # Arguments
    /// * `revoke` - A boolean flag indicating whether the message should be revoked or not.
    fn delete(&self, entry: &MessageEntry, revoke: bool) {
        if entry.sender_id() != self.app_context.store().me() {
            self.send(Action::StatusMessage(
                "Only your own messages can be deleted.".into(),
            ));
            return;
        }
        let message_id = entry.id();
        self.send(Action::DeleteMessages(vec![message_id], revoke));
        self.app_context.store().delete_message(message_id);
    }

    /// Copies the text of a message to the clipboard.
    fn copy(&self, entry: &MessageEntry) {
        let message = entry.message_content_to_string();
        match Clipboard::new().and_then(|mut clipboard| clipboard.set_text(&message)) {
            Ok(()) => self.send(Action::StatusMessage("Message yanked".into())),
            Err(e) => {
                tracing::warn!("Clipboard unavailable (copy message): {}", e);
                self.send(Action::StatusMessage(format!(
                    "Can't copy the message: {e}"
                )));
            }
        }
    }

    /// Edits a message. Only our own messages can be edited.
    /// Puts a message in the prompt to edit; false if it can't be edited.
    fn edit(&self, entry: &MessageEntry) -> bool {
        if entry.sender_id() != self.app_context.store().me() {
            self.send(Action::StatusMessage(
                "Only your own messages can be edited.".into(),
            ));
            return false;
        }
        // Media messages edit their caption
        let text = match entry.media() {
            Some(media) if !media.kind.has_caption() => {
                self.send(Action::StatusMessage(
                    "Stickers and round videos have no caption.".into(),
                ));
                return false;
            }
            Some(_) => entry.caption().unwrap_or_default(),
            None => entry.message_content_to_string(),
        };
        // The prompt must be focused first: actions go to the focused component.
        self.send(Action::FocusComponent(ComponentName::Prompt));
        self.send(Action::EditMessage(entry.id(), text));
        true
    }

    /// Replies to a message.
    /// Focuses the prompt and sets reply mode so the user can type in the same prompt used for sending/editing.
    fn reply(&self, entry: &MessageEntry) {
        self.send(Action::FocusComponent(ComponentName::Prompt));
        self.send(Action::ReplyMessage(
            entry.id(),
            entry.message_content_to_string(),
        ));
    }

    /// Wraps each line with a border span on one side only (reply-target border-only highlight).
    /// Messages from others: `│` at the start of each line. Messages from me: `│` at the end.
    /// This keeps borders aligned and avoids broken vertical bars under each other.
    /// The image shown under a media message in the chat: one downloaded
    /// already, or one `[media]` lets load without being asked.
    #[cfg(feature = "media-preview")]
    fn preview_file(
        media: crate::settings::Media,
        entry: &MessageEntry,
    ) -> Option<&tgrs_core::model::MediaFile> {
        entry
            .media()?
            .inline_preview()
            .filter(|file| file.downloaded_path().is_some() || media.auto_downloads(file.size))
    }

    /// Rows reserved under a message for its preview.
    fn preview_rows(_media: crate::settings::Media, _entry: &MessageEntry) -> u16 {
        #[cfg(feature = "media-preview")]
        if Self::preview_file(_media, _entry).is_some() {
            return crate::ui::preview::CHAT_PREVIEW_ROWS;
        }
        0
    }

    /// Refreshes the messages from the store and places the selection: on the message it
    /// was on, on a message jumped to, or on the newest one when there was none, when asked
    /// for, or when it was on the newest and newer ones came.
    fn sync_selection(&mut self) {
        // Capture selection by ID before any clear, so we can restore viewport on redraw (e.g. when unfocused)
        let selected_message_id_before = self
            .message_list_state
            .selected()
            .and_then(|idx| self.message_list.get(idx).map(|m| m.id()));

        if !self.focused {
            self.message_list_state.select(None);
        }

        // Always refresh message list from store (no local filtering; search is server-side).
        let selected_message_id = selected_message_id_before;
        let prev_len = self.message_list.len();
        self.refresh_message_list_from_store();

        // After jump-to-message: select the target and clear the flag
        let jump_target = self.app_context.store().jump_target_message_id().as_i64();
        if jump_target != 0 {
            self.app_context.store().set_jump_target_message_id_i64(0);
            if let Some(idx) = self.message_list.iter().position(|m| m.id() == jump_target) {
                self.message_list_state.select(Some(idx));
            }
        } else {
            // Alt+C restore order: jump to latest message
            if self.request_jump_to_latest {
                self.request_jump_to_latest = false;
                if !self.message_list.is_empty()
                    && let Some(newest_id) = self.app_context.store().newest_message_id()
                    && let Some(new_idx) =
                        self.message_list.iter().position(|m| m.id() == newest_id)
                {
                    self.message_list_state.select(Some(new_idx));
                }
            } else {
                // Restore selection by message ID when possible
                let selection_restored = selected_message_id.and_then(|id| {
                    self.message_list
                        .iter()
                        .position(|m| m.id() == id)
                        .map(|idx| {
                            self.message_list_state.select(Some(idx));
                            id
                        })
                });
                // When we have no valid selection (e.g. just entered chat), jump to latest by ID.
                // When list grew and we were at bottom (selected was newest), stay at bottom.
                let at_bottom = selection_restored
                    .zip(self.app_context.store().newest_message_id())
                    .is_some_and(|(sel_id, newest_id)| sel_id == newest_id);
                let should_jump_to_latest = selection_restored.is_none()
                    || (at_bottom && prev_len < self.message_list.len());
                if should_jump_to_latest
                    && !self.message_list.is_empty()
                    && let Some(newest_id) = self.app_context.store().newest_message_id()
                    && let Some(new_idx) =
                        self.message_list.iter().position(|m| m.id() == newest_id)
                {
                    self.message_list_state.select(Some(new_idx));
                }
            }
        }
    }

    /// Draws the previews of the messages fully on screen, loading missing
    /// ones. `heights` and `slots` follow the list's items, newest first, as
    /// they're stacked up from the bottom of `inner`.
    #[cfg(feature = "media-preview")]
    fn draw_previews(
        &mut self,
        frame: &mut ratatui::Frame<'_>,
        inner: Rect,
        heights: &[u16],
        slots: &[PreviewSlot],
    ) {
        use crate::{
            settings::HighlightGroup,
            ui::preview::{CHAT_PREVIEW_COLUMNS, CHAT_PREVIEW_ROWS},
            widgets::message,
        };
        use ratatui::layout::Alignment;

        let indent = message::MESSAGE_PREFIX_WIDTH;
        let width = CHAT_PREVIEW_COLUMNS.min(inner.width.saturating_sub(2 * indent));
        let placeholder_style = self.app_context.style(HighlightGroup::Placeholder);
        let mut bottom = inner.bottom();
        let offset = self.message_list_state.offset();
        for (height, slot) in heights.iter().zip(slots).skip(offset) {
            // Partly visible items are cut: skip their image
            if *height > bottom - inner.y {
                break;
            }
            let top = bottom - height;
            if let Some((message_id, file, row)) = slot {
                if let Some(action) = self.previews.request(*message_id, file) {
                    self.send(action);
                }
                let area = Rect::new(inner.x + indent, top + row, width, CHAT_PREVIEW_ROWS);
                self.previews
                    .draw(frame, file.id, area, Alignment::Left, placeholder_style);
            }
            bottom = top;
        }
    }
}

/// Implement the `HandleFocus` trait for the `ChatWindow` struct.
/// This trait allows the `ChatListWindow` to be focused or unfocused.
impl HandleFocus for ChatWindow {
    /// Set the `focused` flag for the `ChatWindow`.
    fn focus(&mut self) {
        self.focused = true;
    }
    /// Set the `focused` flag for the `ChatWindow`.
    fn unfocus(&mut self) {
        self.focused = false;
    }
}

/// Implement the `Component` trait for the `ChatListWindow` struct.
impl Component for ChatWindow {
    fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> std::io::Result<()> {
        self.action_tx = Some(tx);
        Ok(())
    }

    fn handle_mouse_events(
        &mut self,
        mouse: crossterm::event::MouseEvent,
    ) -> std::io::Result<Option<Action>> {
        if !self.focused {
            return Ok(None);
        }
        match mouse.kind {
            MouseEventKind::ScrollDown => Ok(Some(Action::ChatWindowPrevious)),
            MouseEventKind::ScrollUp => Ok(Some(Action::ChatWindowNext)),
            _ => Ok(None),
        }
    }

    fn update(&mut self, action: Action) {
        match action {
            Action::ChatWindowNext => self.next(),
            Action::ChatWindowPrevious => self.previous(),
            Action::ChatWindowUnselect => {
                if !self.selected_messages.is_empty() {
                    self.selected_messages.clear();
                    self.send(Action::StatusMessage("Selection cleared".into()));
                } else {
                    self.unselect();
                }
            }
            Action::SelectedMessage(command) => self.run_on_selected(command),
            Action::RunMessageCommand(command, message_id) => {
                self.run_command(command, message_id);
            }
            Action::ShowMessageActions => match self.selected_message_id() {
                Some(message_id) => self.send(Action::ShowMessageActionsFor(message_id)),
                None => self.send(Action::StatusMessage("Select a message first.".into())),
            },
            Action::JumpCompleted(_message_id) => {
                // Selection by message_id is applied in draw() when jump_target_message_id is set
            }
            Action::ChatWindowSortWithString(_) => {
                // No-op: chat message search is server-side only (search overlay)
            }
            Action::ChatWindowRestoreSort => {
                self.request_jump_to_latest = true;
            }
            Action::ChatWindowSearch | Action::ChatListSearch => {
                // Handled by CoreWindow: opens search overlay or focuses ChatList
            }
            Action::LoadPinnedMessages => {}
            #[cfg(feature = "media-preview")]
            Action::PreviewDecoded(payload) => self.previews.decoded(payload),
            Action::Key(key_code, modifiers) if self.focused => {
                let has_message_pins = !self
                    .app_context
                    .store()
                    .open_chat_pinned_snapshot()
                    .is_empty();
                match key_code {
                    KeyCode::Char('r') if modifiers.alt => {
                        // Alt+R: switch to ChatList search (handled by CoreWindow)
                        if let Some(tx) = self.action_tx.as_ref() {
                            let _ = tx.send(Action::ChatListSearch);
                        }
                    }
                    // Shift+Tab: open pinned popup when keymap misses modifier quirks.
                    KeyCode::BackTab if has_message_pins => {
                        if let Some(tx) = self.action_tx.as_ref() {
                            let _ = tx.send(Action::ShowPinnedMessagesPopup);
                        }
                    }
                    KeyCode::Tab if modifiers.shift && has_message_pins => {
                        if let Some(tx) = self.action_tx.as_ref() {
                            let _ = tx.send(Action::ShowPinnedMessagesPopup);
                        }
                    }
                    KeyCode::Char('v') if !modifiers.control && !modifiers.alt => {
                        self.toggle_multi_select();
                    }
                    KeyCode::Esc if !self.selected_messages.is_empty() => {
                        self.selected_messages.clear();
                        self.send(Action::StatusMessage("Selection cleared".into()));
                    }
                    KeyCode::Up => self.next(),
                    KeyCode::Down => {
                        self.previous();
                    }
                    KeyCode::Tab if !modifiers.shift => {
                        self.next();
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, frame: &mut ratatui::Frame<'_>, area: Rect) -> std::io::Result<()> {
        self.sync_selection();
        let app_context = Arc::clone(&self.app_context);
        let theme = app_context.theme();
        let areas = view::areas(area, view_model::has_pins(self));
        let vm = view_model::build(self, areas.list);
        // The list widget counts from the newest message; the screen, from the oldest
        let item_count = self.message_list.len() + usize::from(vm.loading.is_some());
        let from_oldest = |i: usize| item_count.saturating_sub(1).saturating_sub(i);
        let selected = self.message_list_state.selected();
        self.message_list_state.select(selected.map(from_oldest));
        let Some(drawn) = view::draw(frame, &areas, theme, &vm, &mut self.message_list_state)
        else {
            // No chat open: nothing was laid out
            self.message_list_state.select(selected);
            return Ok(());
        };
        #[cfg(feature = "media-preview")]
        {
            // Newest first, as the list stacks them up from the bottom
            let entries = &self.message_list[vm.first_laid_out..];
            let media = app_context.media();
            let (mut heights, mut slots): (Vec<u16>, Vec<PreviewSlot>) = drawn
                .iter()
                .enumerate()
                .map(|(index, (height, row))| {
                    let slot = entries.get(index).and_then(|entry| {
                        row.zip(Self::preview_file(media, entry))
                            .map(|(row, file)| (entry.id(), file.clone(), row))
                    });
                    (*height, slot)
                })
                .unzip();
            heights.reverse();
            slots.reverse();
            self.draw_previews(frame, areas.list, &heights, &slots);
        }
        #[cfg(not(feature = "media-preview"))]
        let _ = drawn;
        let shown = self.message_list_state.selected();
        self.message_list_state.select(shown.map(from_oldest));
        Ok(())
    }
}

pub mod view;
pub mod view_model;

#[cfg(test)]
mod tests;
