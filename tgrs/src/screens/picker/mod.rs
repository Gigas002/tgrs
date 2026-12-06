//! Picks a reaction to toggle on a message, or one of its links to open.
//!
//! ```text
//! ┌ Choose reaction ──┐
//! │ ▸ 👍              │
//! │   ❤               │
//! │   🎉              │
//! └───────────────────┘
//! ```

use crate::{
    app::action::{Action, PickerKind},
    app::context::AppContext,
    ui::component_traits::{Component, HandleFocus},
    ui::mouse::{self, MouseHit},
};
use crossterm::event::{KeyCode, MouseEvent};
use ratatui::{Frame, layout::Rect};
use std::{io, sync::Arc};
use tokio::sync::mpsc::UnboundedSender;

/// The key that picks the entry at `index` directly: 1-9, then 0.
pub fn indexed_shortcut(index: usize) -> Option<char> {
    match index {
        0..=8 => char::from_digit(u32::try_from(index + 1).ok()?, 10),
        9 => Some('0'),
        _ => None,
    }
}

/// Popup to pick a reaction to toggle on a message, or a link to open.
pub struct Picker {
    app_context: Arc<AppContext>,
    name: String,
    action_tx: Option<UnboundedSender<Action>>,
    focused: bool,
    kind: Option<PickerKind>,
    selected: usize,
    /// Where the picker was drawn and its scroll offset, for mouse clicks.
    last_popup: Option<(Rect, usize)>,
}

impl Picker {
    /// A picker, closed, reading `app_context`.
    pub fn new(app_context: Arc<AppContext>) -> Self {
        Picker {
            app_context,
            name: String::new(),
            action_tx: None,
            focused: false,
            kind: None,
            selected: 0,
            last_popup: None,
        }
    }

    /// Sets the name it is known by in logs.
    pub fn with_name(mut self, name: impl AsRef<str>) -> Self {
        self.name = name.as_ref().to_string();
        self
    }

    fn len(&self) -> usize {
        match &self.kind {
            Some(PickerKind::Reactions { reactions, .. }) => reactions.len(),
            Some(PickerKind::Links(links)) => links.len(),
            None => 0,
        }
    }

    fn move_selection(&mut self, forward: bool) {
        let len = self.len();
        if len == 0 {
            return;
        }
        self.selected = if forward {
            (self.selected + 1) % len
        } else {
            (self.selected + len - 1) % len
        };
    }

    /// Closes the picker and acts on the entry at `index`.
    fn pick(&mut self, index: usize) {
        let action = match &self.kind {
            Some(PickerKind::Reactions {
                message_id,
                reactions,
            }) => reactions.get(index).map(|reaction| {
                Action::SetReaction(*message_id, reaction.emoji.clone(), !reaction.chosen)
            }),
            Some(PickerKind::Links(links)) => links.get(index).cloned().map(Action::OpenUrl),
            None => None,
        };
        let (Some(action), Some(tx)) = (action, self.action_tx.as_ref()) else {
            return;
        };
        let _ = tx.send(Action::HidePicker);
        let _ = tx.send(action);
    }

    /// What is being picked, while open.
    #[cfg(test)]
    pub fn kind(&self) -> Option<&PickerKind> {
        self.kind.as_ref()
    }
}

impl HandleFocus for Picker {
    fn focus(&mut self) {
        self.focused = true;
    }

    fn unfocus(&mut self) {
        self.focused = false;
    }
}

impl Component for Picker {
    fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> io::Result<()> {
        self.action_tx = Some(tx);
        Ok(())
    }

    fn update(&mut self, action: Action) {
        match action {
            Action::ShowPicker(kind) => {
                self.kind = Some(kind);
                self.selected = 0;
            }
            Action::HidePicker => {
                self.kind = None;
                self.last_popup = None;
            }
            Action::PickerPrevious => self.move_selection(false),
            Action::PickerNext => self.move_selection(true),
            Action::PickerConfirm => self.pick(self.selected),
            Action::Key(KeyCode::Char(c), _) if self.kind.is_some() => {
                if let Some(index) = (0..self.len()).find(|&i| indexed_shortcut(i) == Some(c)) {
                    self.selected = index;
                    self.pick(index);
                }
            }
            _ => {}
        }
    }

    /// The wheel moves the highlight; a click highlights an entry, and a
    /// click on the highlighted entry picks it.
    fn handle_mouse_events(&mut self, mouse: MouseEvent) -> io::Result<Option<Action>> {
        let Some((popup, offset)) = self.last_popup else {
            return Ok(None);
        };
        match mouse::list_hit(mouse, popup, offset) {
            MouseHit::Previous => self.move_selection(false),
            MouseHit::Next => self.move_selection(true),
            MouseHit::Outside => return Ok(Some(Action::HidePicker)),
            MouseHit::Line(index) if index == self.selected => self.pick(index),
            MouseHit::Line(index) if index < self.len() => self.selected = index,
            MouseHit::Line(_) | MouseHit::None => {}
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
