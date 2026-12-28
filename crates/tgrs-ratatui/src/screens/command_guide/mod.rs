//! The command guide: every key binding, by pane and popup, then how media, the mouse
//! and the keymap file work. Scrolls; closes with Esc.
//!
//! ```text
//! ┌──────────────── Command Guide ────────────────┐
//! │Command Guide - Keybindings                    │
//! │                                               │
//! │Scroll: ↑/↓ PgUp/PgDn  |  Close: Esc or Alt+F1 │
//! │                                               │
//! │[Everywhere]                                   │
//! │                                               │
//! │Alt+1                - Focus the chat list     │
//! └───────────────────────────────────────────────┘
//! ```

use crate::{
    app::action::Action,
    app::context::AppContext,
    ui::component_traits::{Component, HandleFocus},
};
use ratatui::{Frame, layout::Rect};
use std::{io, sync::Arc};
use tokio::sync::mpsc::UnboundedSender;

/// `CommandGuide` is a struct that represents a popup window displaying keybindings.
/// It shows all available keybindings organized by component and explains configuration options.
pub struct CommandGuide {
    /// The application context.
    app_context: Arc<AppContext>,
    /// The name of the `CommandGuide`.
    name: String,
    /// An unbounded sender that send action for processing.
    action_tx: Option<UnboundedSender<Action>>,
    /// Indicates whether the `CommandGuide` is focused or not.
    focused: bool,
    /// Indicates whether the command guide should be shown.
    visible: bool,
    /// Vertical scroll offset (number of lines scrolled).
    scroll_offset: u16,
    /// Last inner area height (from previous draw) for clamping scroll in update.
    last_inner_height: u16,
    /// Last content line count (from previous draw) for max scroll.
    last_content_lines: usize,
}

impl CommandGuide {
    /// Create a new instance of the `CommandGuide` struct.
    ///
    /// # Arguments
    /// * `app_context` - An Arc wrapped AppContext struct.
    ///
    /// # Returns
    /// * `Self` - The new instance of the `CommandGuide` struct.
    pub fn new(app_context: Arc<AppContext>) -> Self {
        CommandGuide {
            app_context,
            name: "".to_string(),
            action_tx: None,
            focused: false,
            visible: false,
            scroll_offset: 0,
            last_inner_height: 0,
            last_content_lines: 0,
        }
    }

    /// Set the name of the `CommandGuide`.
    ///
    /// # Arguments
    /// * `name` - The name of the `CommandGuide`.
    ///
    /// # Returns
    /// * `Self` - The modified instance of the `CommandGuide`.
    pub fn with_name(mut self, name: impl AsRef<str>) -> Self {
        self.name = name.as_ref().to_string();
        self
    }

    /// Show the command guide.
    pub fn show(&mut self) {
        self.visible = true;
        self.scroll_offset = 0;
    }

    /// Hide the command guide.
    pub fn hide(&mut self) {
        self.visible = false;
    }

    /// Check if the command guide is visible.
    pub fn is_visible(&self) -> bool {
        self.visible
    }
}

impl HandleFocus for CommandGuide {
    fn focus(&mut self) {
        self.focused = true;
    }

    fn unfocus(&mut self) {
        self.focused = false;
    }
}

impl Component for CommandGuide {
    fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> io::Result<()> {
        self.action_tx = Some(tx);
        Ok(())
    }

    fn update(&mut self, action: Action) {
        match action {
            Action::ShowCommandGuide => {
                self.show();
            }
            Action::HideCommandGuide => {
                self.hide();
            }
            Action::Key(key_code, _modifiers) if self.visible => match key_code {
                crossterm::event::KeyCode::Up => {
                    self.scroll_offset = self.scroll_offset.saturating_sub(1);
                }
                crossterm::event::KeyCode::Down => {
                    let max_scroll = self
                        .last_content_lines
                        .saturating_sub(self.last_inner_height as usize)
                        .min(u16::MAX as usize) as u16;
                    self.scroll_offset = (self.scroll_offset + 1).min(max_scroll);
                }
                crossterm::event::KeyCode::PageUp => {
                    let page = self.last_inner_height;
                    self.scroll_offset = self.scroll_offset.saturating_sub(page);
                }
                crossterm::event::KeyCode::PageDown => {
                    let max_scroll = self
                        .last_content_lines
                        .saturating_sub(self.last_inner_height as usize)
                        .min(u16::MAX as usize) as u16;
                    let page = self.last_inner_height;
                    self.scroll_offset = (self.scroll_offset + page).min(max_scroll);
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn draw(&mut self, frame: &mut Frame<'_>, area: Rect) -> io::Result<()> {
        let Some(vm) = view_model::build(self) else {
            return Ok(());
        };
        let inner_height = view::draw(
            frame,
            area,
            &self.app_context.look().theme,
            &vm,
            self.scroll_offset,
        );
        self.last_content_lines = vm.lines.len();
        self.last_inner_height = inner_height;
        self.scroll_offset = self.scroll_offset.min(view::max_scroll(&vm, inner_height));
        Ok(())
    }
}

pub mod view;
pub mod view_model;

#[cfg(test)]
mod tests;
