//! The leader menu: Space, then a key from `[leader_menu]`, like `1` to hide the chat
//! list. Its entries in one column, or two when they don't fit.
//!
//! ```text
//! ┌ Space ───────────────────────────────────────────────────────┐
//! │ ▸     1 Toggle the chat list          d Active sessions      │
//! │       2 Toggle the topic list         e Edit your profile    │
//! │       / Search messages           Space Search chats         │
//! └──────────────────────────────────────────────────────────────┘
//! ```

use crate::{
    app::action::Action,
    app::context::AppContext,
    settings::ActionBinding,
    ui::component_name::ComponentName,
    ui::component_traits::{Component, HandleFocus},
    ui::mouse::{self, MouseHit},
};
use crossterm::event::MouseEvent;
use ratatui::{Frame, layout::Rect};
use std::{io, sync::Arc};
use tokio::sync::mpsc::UnboundedSender;

/// One entry of the menu: a `[leader_menu]` key and what it runs.
#[derive(Debug, Clone, PartialEq)]
pub struct LeaderEntry {
    /// The key.
    pub key: String,
    /// What it does.
    pub description: String,
    /// What it runs.
    pub action: Action,
}

/// Where the menu was drawn, for mouse clicks.
#[derive(Debug, Clone, Copy)]
struct Layout {
    popup: Rect,
    /// The first entry shown.
    offset: usize,
    /// In two columns: the entries in the left one, and the screen column
    /// where the right one starts.
    columns: Option<(usize, u16)>,
}

/// The menu opened by the leader key (Space), like concord's: it lists the
/// `[leader_menu]` keys, e.g. `1` to hide the chat list. The run loop runs
/// the pressed key's command and closes the menu; the arrows, the mouse
/// wheel and clicks move to an entry and Enter or a second click runs it.
pub struct LeaderMenu {
    app_context: Arc<AppContext>,
    name: String,
    action_tx: Option<UnboundedSender<Action>>,
    focused: bool,
    visible: bool,
    selected: usize,
    last_layout: Option<Layout>,
}

impl LeaderMenu {
    /// The leader menu, closed, reading `app_context`.
    pub fn new(app_context: Arc<AppContext>) -> Self {
        LeaderMenu {
            app_context,
            name: String::new(),
            action_tx: None,
            focused: false,
            visible: false,
            selected: 0,
            last_layout: None,
        }
    }

    /// Sets the name it is known by in logs.
    pub fn with_name(mut self, name: impl AsRef<str>) -> Self {
        self.name = name.as_ref().to_string();
        self
    }

    /// Whether `action` moves through the menu rather than being an entry.
    pub fn navigates(action: &Action) -> bool {
        matches!(
            action,
            Action::LeaderMenuPrevious | Action::LeaderMenuNext | Action::LeaderMenuConfirm
        )
    }

    /// Every entry: digits first (the panes), then letters and symbols, then
    /// named keys like Space.
    pub fn entries(&self) -> Vec<LeaderEntry> {
        let Some(section) = self
            .app_context
            .keymap_config()
            .section(ComponentName::LeaderMenu)
        else {
            return Vec::new();
        };
        let mut entries: Vec<LeaderEntry> = section
            .iter()
            .filter_map(|(key, binding)| match binding {
                ActionBinding::Single {
                    action,
                    description,
                } if !Self::navigates(action) && *action != Action::HideLeaderMenu => {
                    Some(LeaderEntry {
                        key: key.to_string(),
                        description: description.clone().unwrap_or_else(|| format!("{action:?}")),
                        action: action.clone(),
                    })
                }
                _ => None,
            })
            .collect();
        entries.sort_by(|a, b| {
            let rank = |key: &str| match key.chars().next() {
                Some(c) if key.len() == 1 && c.is_ascii_digit() => 0,
                _ if key.chars().count() == 1 => 1,
                _ => 2,
            };
            (rank(&a.key), &a.key).cmp(&(rank(&b.key), &b.key))
        });
        entries
    }

    fn move_selection(&mut self, forward: bool) {
        let len = self.entries().len();
        if len == 0 {
            return;
        }
        self.selected = if forward {
            (self.selected + 1) % len
        } else {
            (self.selected + len - 1) % len
        };
    }

    /// Closes the menu and runs the entry at `index`.
    fn activate(&self, index: usize) {
        let (Some(entry), Some(tx)) = (self.entries().into_iter().nth(index), &self.action_tx)
        else {
            return;
        };
        let _ = tx.send(Action::HideLeaderMenu);
        let _ = tx.send(entry.action);
    }

    /// The entry under a click on line `line` at screen column `column`.
    fn entry_at(layout: Layout, line: usize, column: u16) -> usize {
        match layout.columns {
            Some((half, right_x)) if column >= right_x => line + half,
            _ => line,
        }
    }
}

impl HandleFocus for LeaderMenu {
    fn focus(&mut self) {
        self.focused = true;
    }

    fn unfocus(&mut self) {
        self.focused = false;
    }
}

impl Component for LeaderMenu {
    fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> io::Result<()> {
        self.action_tx = Some(tx);
        Ok(())
    }

    fn update(&mut self, action: Action) {
        match action {
            Action::ShowLeaderMenu => {
                self.visible = true;
                self.selected = 0;
            }
            Action::HideLeaderMenu => {
                self.visible = false;
                self.last_layout = None;
            }
            Action::LeaderMenuPrevious => self.move_selection(false),
            Action::LeaderMenuNext => self.move_selection(true),
            Action::LeaderMenuConfirm => self.activate(self.selected),
            _ => {}
        }
    }

    /// The wheel moves the highlight; a click highlights an entry, and a
    /// click on the highlighted entry runs it.
    fn handle_mouse_events(&mut self, mouse: MouseEvent) -> io::Result<Option<Action>> {
        let Some(layout) = self.last_layout else {
            return Ok(None);
        };
        match mouse::list_hit(mouse, layout.popup, layout.offset) {
            MouseHit::Previous => self.move_selection(false),
            MouseHit::Next => self.move_selection(true),
            MouseHit::Outside => return Ok(Some(Action::HideLeaderMenu)),
            MouseHit::Line(line) => {
                let index = Self::entry_at(layout, line, mouse.column);
                if index == self.selected {
                    self.activate(index);
                } else if index < self.entries().len() {
                    self.selected = index;
                }
            }
            MouseHit::None => {}
        }
        Ok(None)
    }

    fn draw(&mut self, frame: &mut Frame<'_>, area: Rect) -> io::Result<()> {
        if let Some(vm) = view_model::build(self) {
            self.last_layout = Some(view::draw(frame, area, &self.app_context.look().theme, &vm));
        }
        Ok(())
    }
}

pub mod view;
pub mod view_model;

#[cfg(test)]
mod tests;
