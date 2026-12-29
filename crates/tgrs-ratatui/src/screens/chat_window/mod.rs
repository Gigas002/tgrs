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
    app::action::{Action, MessageCommand},
    app::context::AppContext,
    ui::component_traits::{Component, HandleFocus},
};
use crossterm::event::{KeyCode, MouseEventKind};
use ratatui::{layout::Rect, widgets::ListState};
use std::sync::Arc;
use tgrs_app::session::{
    Action as SessionAction, Menu, Open,
    timeline::{TimelineRow, TimelineScroll},
};
use tgrs_core::model::MessageEntry;
use tgrs_i18n::t;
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
    /// The session's timeline these messages are of.
    revision: Option<u64>,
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
            revision: None,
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

    /// Moves the cursor `step` messages, stopping at the ends; near them, more messages are
    /// loaded.
    fn step(&mut self, step: isize) {
        self.sync();
        if self.message_list.is_empty() {
            return;
        }
        let last = self.message_list.len() - 1;
        let index = self
            .message_list_state
            .selected()
            .map_or(last, |index| index.saturating_add_signed(step).min(last));
        self.message_list_state.select(Some(index));
        let more = {
            let session = self.app_context.session();
            let row = session.timeline.row_of(self.message_list[index].id());
            row.and_then(|row| session.row_shown(row))
        };
        if let Some(more) = more {
            self.app_context.act(more);
        }
    }

    /// The id of the selected message.
    fn selected_message_id(&self) -> Option<i64> {
        self.message_list_state
            .selected()
            .and_then(|i| self.message_list.get(i))
            .map(MessageEntry::id)
    }

    fn send(&self, action: Action) {
        if let Some(tx) = self.action_tx.as_ref() {
            let _ = tx.send(action);
        }
    }

    /// Runs `command` on the marked messages, or on the one under the cursor.
    fn run_on_selected(&self, command: MessageCommand) {
        let marked = !self.app_context.session().timeline.selected.is_empty();
        let bulk = match command {
            MessageCommand::Copy => Some(SessionAction::CopySelected),
            MessageCommand::Forward => Some(SessionAction::ForwardSelected),
            MessageCommand::DeleteForMe => Some(SessionAction::DeleteSelected(false)),
            MessageCommand::DeleteForEveryone => Some(SessionAction::DeleteSelected(true)),
            _ => None,
        };
        if let Some(bulk) = bulk.filter(|_| marked) {
            return self.app_context.act(bulk);
        }
        let Some(message_id) = self.selected_message_id() else {
            return self.send(Action::StatusMessage(
                t!("tui-chat-select-message-first").into(),
            ));
        };
        match command.op() {
            Some(op) => self.app_context.act(SessionAction::Message(op, message_id)),
            None => self.send(Action::EditInEditor(message_id)),
        }
    }

    /// Marks the message under the cursor, or unmarks it, to act on several at once.
    fn toggle_multi_select(&self) {
        let Some(message_id) = self.selected_message_id() else {
            return;
        };
        self.app_context
            .act(SessionAction::ToggleSelect(message_id));
        let marked = self.app_context.session().timeline.selected.len();
        self.send(Action::StatusMessage(if marked == 0 {
            t!("tui-chat-selection-cleared").into()
        } else {
            t!("tui-chat-selected", count = marked)
        }));
    }

    /// The active sponsored message's `(chat_id, message_id)` in the open channel, if any.
    fn active_sponsored(&self) -> Option<(i64, i64)> {
        let session = self.app_context.session();
        let chat_id = session.open_chat_id();
        let msg = session.timeline.sponsored.first()?;
        (chat_id != 0).then_some((chat_id, msg.message_id))
    }

    fn open_pinned(&self) {
        self.app_context
            .act(SessionAction::Open(Open::PinnedMessages));
    }

    /// Unmarks every message; false when none was marked.
    fn clear_marks(&self) -> bool {
        let marked = !self.app_context.session().timeline.selected.is_empty();
        if marked {
            self.app_context.act(SessionAction::ClearSelection);
            self.send(Action::StatusMessage(
                t!("tui-chat-selection-cleared").into(),
            ));
        }
        marked
    }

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

    /// Reads the session's messages again when they changed. The cursor stays on its message;
    /// it goes to the newest one when it has none, or was on the newest and newer ones came.
    fn sync(&mut self) {
        let (messages, view_sponsored) = {
            let session = self.app_context.session();
            let timeline = &session.timeline;
            if self.revision == Some(timeline.revision) {
                return;
            }
            self.revision = Some(timeline.revision);
            let chat_id = session.open_chat_id();
            let view = timeline
                .sponsored
                .first()
                .filter(|m| {
                    chat_id != 0 && !timeline.viewed_sponsored.contains(&(chat_id, m.message_id))
                })
                .map(|m| (chat_id, m.message_id));
            (timeline.messages.clone(), view)
        };
        if let Some((chat_id, message_id)) = view_sponsored {
            self.app_context.act(SessionAction::ViewSponsoredMessage {
                chat_id,
                message_id,
            });
        }
        let was_newest = self.message_list_state.selected().map(|index| index + 1)
            == Some(self.message_list.len());
        let newer_before = self.message_list.last().map(MessageEntry::id);
        let selected = self.selected_message_id();
        self.message_list = messages;
        let position = |id: i64| self.message_list.iter().position(|m| m.id() == id);
        let index = selected.and_then(position);
        // Older messages came, or the page after a jump: the cursor stays
        let newer_came = newer_before
            .and_then(position)
            .is_some_and(|index| index + 1 < self.message_list.len());
        let newest = self.message_list.len().checked_sub(1);
        self.message_list_state.select(match index {
            Some(_) if was_newest && newer_came => newest,
            Some(index) => Some(index),
            None => newest,
        });
    }

    /// Puts the cursor where the session moved to.
    fn scroll(&mut self, scroll: TimelineScroll) {
        self.sync();
        let index = match scroll {
            TimelineScroll::Bottom => self.message_list.len().checked_sub(1),
            TimelineScroll::Row(row) => {
                let session = self.app_context.session();
                // A divider scrolls to the message under it
                session
                    .timeline
                    .rows
                    .iter()
                    .skip(row)
                    .find_map(|row| match row {
                        TimelineRow::Message { msg_index, .. } => Some(*msg_index),
                        _ => None,
                    })
            }
        };
        if index.is_some_and(|index| index < self.message_list.len()) {
            self.message_list_state.select(index);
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
            Action::ChatWindowNext => self.step(-1),
            Action::ChatWindowPrevious => self.step(1),
            Action::ChatWindowUnselect => {
                if !self.clear_marks() {
                    self.message_list_state.select(None);
                }
            }
            Action::SelectedMessage(command) => self.run_on_selected(command),
            Action::OpenSponsoredMessage => {
                if let Some((chat_id, message_id)) = self.active_sponsored() {
                    self.app_context.act(SessionAction::ClickSponsoredMessage {
                        chat_id,
                        message_id,
                    });
                }
            }
            Action::ShowSponsoredInfo => {
                if let Some((chat_id, message_id)) = self.active_sponsored() {
                    self.app_context.act(SessionAction::OpenSponsoredInfo {
                        chat_id,
                        message_id,
                    });
                }
            }
            Action::ShowMessageActions => match self.selected_message_id() {
                Some(message_id) => {
                    let chat_id = self.app_context.store().open_chat_id_i64();
                    self.app_context.act(SessionAction::OpenMenu(Menu::Message {
                        chat_id,
                        message_id,
                    }));
                }
                None => self.send(Action::StatusMessage(
                    t!("tui-chat-select-message-first").into(),
                )),
            },
            Action::SessionChanged => self.sync(),
            Action::Scroll(scroll) => self.scroll(scroll),
            #[cfg(feature = "media-preview")]
            Action::PreviewDecoded(payload) => self.previews.decoded(payload),
            Action::Key(key_code, modifiers) if self.focused => {
                let has_message_pins = !self
                    .app_context
                    .store()
                    .open_chat_pinned_snapshot()
                    .is_empty();
                match key_code {
                    // Alt+R: search the chats (handled by CoreWindow)
                    KeyCode::Char('r') if modifiers.alt => self.send(Action::ChatListSearch),
                    // Shift+Tab: the pinned messages, when the keymap misses modifier quirks
                    KeyCode::BackTab if has_message_pins => self.open_pinned(),
                    KeyCode::Tab if modifiers.shift && has_message_pins => self.open_pinned(),
                    KeyCode::Char('v') if !modifiers.control && !modifiers.alt => {
                        self.toggle_multi_select();
                    }
                    KeyCode::Esc => {
                        self.clear_marks();
                    }
                    KeyCode::Up => self.step(-1),
                    KeyCode::Down => self.step(1),
                    KeyCode::Tab if !modifiers.shift => self.step(-1),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn draw(&mut self, frame: &mut ratatui::Frame<'_>, area: Rect) -> std::io::Result<()> {
        self.sync();
        let app_context = Arc::clone(&self.app_context);
        let look = app_context.look();
        let theme = &look.theme;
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
