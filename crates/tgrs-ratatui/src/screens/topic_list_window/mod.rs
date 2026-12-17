//! The topics of the open forum chat, in a pane right of the chat list.
//!
//! ```text
//! ┌ Topics ────────────────────────┐
//! │                                │
//! │▸ # General                12:30│
//! │     Ferris: hello          @ 2 │
//! └────────────────────────────────┘
//! ```

use crate::app::action::Action;
use crate::app::context::AppContext;
use crate::ui::component_name::ComponentName;
use crate::ui::component_traits::{Component, HandleFocus};
use crate::widgets::list_row;
use crossterm::event::{MouseButton, MouseEventKind};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::widgets::ListState;
use std::sync::Arc;
use tgrs_core::model::TopicEntry;
use tgrs_ratatui_ui::atoms::pane;
use tokio::sync::mpsc::UnboundedSender;

/// `TopicListWindow` lists the topics of the open forum chat; opening one
/// shows its messages in the chat.
pub struct TopicListWindow {
    /// The application context.
    app_context: Arc<AppContext>,
    /// The name of the `TopicListWindow`.
    name: String,
    /// An unbounded sender that send action for processing.
    command_tx: Option<UnboundedSender<Action>>,
    /// The topics shown, refreshed from the store before each use.
    visible_topics: Vec<TopicEntry>,
    /// The selected topic, kept by id while topics move around.
    selected_topic_id: Option<i32>,
    /// The state of the list.
    topic_list_state: ListState,
    /// Indicates whether the `TopicListWindow` is focused or not.
    focused: bool,
    /// Where the rows were drawn last (for click-to-select item when focused).
    last_list_area: Option<Rect>,
    /// First visible item index after last draw (used for click-to-item).
    last_list_offset: Option<usize>,
}

impl TopicListWindow {
    /// Create a new instance of the `TopicListWindow` struct.
    pub fn new(app_context: Arc<AppContext>) -> Self {
        TopicListWindow {
            app_context,
            name: String::new(),
            command_tx: None,
            visible_topics: Vec::new(),
            selected_topic_id: None,
            topic_list_state: ListState::default(),
            focused: false,
            last_list_area: None,
            last_list_offset: None,
        }
    }

    /// Set the name of the `TopicListWindow`.
    pub fn with_name(mut self, name: impl AsRef<str>) -> Self {
        self.name = name.as_ref().to_string();
        self
    }

    /// Reloads the topics from the store. The selection stays on its topic,
    /// or goes to the open one, or the first.
    fn refresh(&mut self) {
        let store = self.app_context.store();
        self.visible_topics = store.open_chat_topics_snapshot();
        let index = [self.selected_topic_id, store.open_topic_id()]
            .into_iter()
            .flatten()
            .find_map(|id| self.visible_topics.iter().position(|t| t.topic_id == id))
            .or((!self.visible_topics.is_empty()).then_some(0));
        self.select(index);
    }

    fn select(&mut self, index: Option<usize>) {
        self.topic_list_state.select(index);
        self.selected_topic_id = index
            .and_then(|index| self.visible_topics.get(index))
            .map(|topic| topic.topic_id);
    }

    /// Moves the selection `step` topics, stopping at the ends.
    fn step(&mut self, step: isize) {
        self.refresh();
        if self.visible_topics.is_empty() {
            return;
        }
        let last = self.visible_topics.len() - 1;
        let index = self
            .topic_list_state
            .selected()
            .map_or(0, |index| index.saturating_add_signed(step).min(last));
        self.select(Some(index));
    }

    /// Opens the selected topic: its messages replace the chat's.
    fn confirm_selection(&mut self) {
        self.refresh();
        let Some(topic) = self
            .topic_list_state
            .selected()
            .and_then(|index| self.visible_topics.get(index))
        else {
            return;
        };
        let store = self.app_context.store();
        let action_tx = self.app_context.action_tx();
        if store.open_topic_id() != Some(topic.topic_id) {
            store.set_open_topic_id(Some(topic.topic_id));
            store.clear_open_chat_messages();
            store.set_open_chat_pinned(Vec::new());
            store.set_jump_target_message_id_i64(0);
            store.clear_reply_message();
            let _ = action_tx.send(Action::HideChatWindowReply);
            let _ = action_tx.send(Action::GetChatHistory);
        }
        let _ = action_tx.send(Action::FocusComponent(ComponentName::Prompt));
        let _ = action_tx.send(Action::LoadPinnedMessages);
        let _ = action_tx.send(Action::ViewAllMessages);
    }
}

impl HandleFocus for TopicListWindow {
    fn focus(&mut self) {
        self.focused = true;
    }
    fn unfocus(&mut self) {
        self.focused = false;
    }
}

impl Component for TopicListWindow {
    fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> std::io::Result<()> {
        self.command_tx = Some(tx);
        Ok(())
    }

    fn handle_mouse_events(
        &mut self,
        mouse: crossterm::event::MouseEvent,
    ) -> std::io::Result<Option<Action>> {
        match mouse.kind {
            MouseEventKind::ScrollDown if self.focused => Ok(Some(Action::TopicListNext)),
            MouseEventKind::ScrollUp if self.focused => Ok(Some(Action::TopicListPrevious)),
            // The first click focuses the pane (CoreWindow), the next opens a topic
            MouseEventKind::Down(MouseButton::Left) if self.focused => {
                let Some(area) = self.last_list_area else {
                    return Ok(None);
                };
                let offset = self.last_list_offset.unwrap_or(0);
                let index = pane::item_at(area, mouse.column, mouse.row, offset, list_row::ROWS);
                match index {
                    Some(index) if index < self.visible_topics.len() => {
                        self.select(Some(index));
                        Ok(Some(Action::TopicListOpen))
                    }
                    _ => Ok(None),
                }
            }
            _ => Ok(None),
        }
    }

    fn update(&mut self, action: Action) {
        match action {
            Action::TopicListNext => self.step(1),
            Action::TopicListPrevious => self.step(-1),
            Action::TopicListOpen => self.confirm_selection(),
            // A newly opened chat starts at its first topic
            Action::LoadForumTopics => self.select(None),
            _ => {}
        }
    }

    fn draw(&mut self, frame: &mut Frame<'_>, area: Rect) -> std::io::Result<()> {
        let app_context = Arc::clone(&self.app_context);
        self.refresh();
        let vm = view_model::build(self);
        self.last_list_area = Some(view::draw(
            frame,
            area,
            app_context.theme(),
            &vm,
            &mut self.topic_list_state,
        ));
        if !self.visible_topics.is_empty() {
            self.last_list_offset = Some(self.topic_list_state.offset());
        }
        Ok(())
    }
}

pub mod view;
pub mod view_model;

#[cfg(test)]
mod tests;
