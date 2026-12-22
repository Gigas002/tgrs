//! What can be done with a chat (mute, archive, pin, block, report, clear, delete), with
//! the chat list key of each. Leaving or deleting the chat runs only when picked a second
//! time; actions the chat doesn't allow say why.
//!
//! ```text
//! ┌ 👤 Ferris ────────────────────────────────────┐
//! │ ▸ m mute                                      │
//! │   A archive                                   │
//! │   P pin chat                                  │
//! │   X clear history (not allowed here)          │
//! │   D delete chat                               │
//! └───────────────────────────────────────────────┘
//! ```

use crate::{
    app::action::Action,
    app::context::AppContext,
    app::event::Event,
    ui::component_name::ComponentName,
    ui::component_traits::{Component, HandleFocus},
};
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::{Frame, layout::Rect};
use std::{io, sync::Arc};
use tgrs_core::model::{ChatCommand, ChatState};
use tokio::sync::mpsc::UnboundedSender;

/// What running `command` on `chat_id` from a key does: commands that need a
/// confirmation open the menu waiting for it, others run right away.
pub fn chat_command_action(command: ChatCommand, chat_id: i64) -> Action {
    if command.needs_confirmation() {
        Action::ShowChatActionsFor(chat_id, Some(command))
    } else {
        run_action(command, chat_id)
    }
}

/// What runs `command` on `chat_id`, once confirmed if it needs to be.
fn run_action(command: ChatCommand, chat_id: i64) -> Action {
    match command {
        ChatCommand::Report => Action::ShowReport(chat_id, Vec::new()),
        _ => Action::RunChatCommand(command, chat_id),
    }
}

/// One row of the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
struct MenuItem {
    command: ChatCommand,
    label: &'static str,
    /// Why the action doesn't apply to the chat, if it doesn't.
    disabled: Option<&'static str>,
}

/// Popup listing what can be done with a chat, with the chat list key of each
/// action. Leaving or deleting the chat runs only when picked a second time.
pub struct ChatActions {
    app_context: Arc<AppContext>,
    name: String,
    action_tx: Option<UnboundedSender<Action>>,
    focused: bool,
    /// The chat the menu is for, while it's shown.
    chat: Option<ChatState>,
    items: Vec<MenuItem>,
    selected: usize,
    /// The command picked once, waiting to be picked again.
    armed: Option<ChatCommand>,
    /// Popup bounds and first visible row from the most recent draw.
    last_popup: Option<(Rect, usize)>,
}

impl ChatActions {
    /// The chat actions popup, closed, reading `app_context`.
    pub fn new(app_context: Arc<AppContext>) -> Self {
        ChatActions {
            app_context,
            name: String::new(),
            action_tx: None,
            focused: false,
            chat: None,
            items: Vec::new(),
            selected: 0,
            armed: None,
            last_popup: None,
        }
    }

    /// Sets the name it is known by in logs.
    pub fn with_name(mut self, name: impl AsRef<str>) -> Self {
        self.name = name.as_ref().to_string();
        self
    }

    fn items_for(state: &ChatState) -> Vec<MenuItem> {
        ChatCommand::ALL
            .into_iter()
            .map(|command| MenuItem {
                command,
                label: command.label(state),
                disabled: command.unavailable(state),
            })
            .collect()
    }

    /// Shows the menu for `chat_id`, with `armed` selected and waiting for
    /// its confirmation.
    fn show(&mut self, chat_id: i64, armed: Option<ChatCommand>) {
        let Some(state) = self.app_context.store().chat_state(chat_id) else {
            self.chat = None;
            return;
        };
        self.items = Self::items_for(&state);
        self.chat = Some(state);
        self.armed = armed;
        self.selected = armed
            .and_then(|armed| self.items.iter().position(|item| item.command == armed))
            .unwrap_or(0);
    }

    fn move_selection(&mut self, forward: bool) {
        let len = self.items.len();
        if len == 0 {
            return;
        }
        self.armed = None;
        self.selected = if forward {
            (self.selected + 1) % len
        } else {
            (self.selected + len - 1) % len
        };
    }

    /// Runs the action at `index` on the chat and closes the menu; one that
    /// needs a confirmation waits for a second time.
    fn activate(&mut self, index: usize) {
        let (Some(item), Some(chat)) = (self.items.get(index).cloned(), self.chat.as_ref()) else {
            return;
        };
        let Some(tx) = self.action_tx.clone() else {
            return;
        };
        if let Some(reason) = item.disabled {
            let _ = tx.send(Action::StatusMessage(format!(
                "Can't {}: {reason}.",
                item.label
            )));
            return;
        }
        if item.command.needs_confirmation() && self.armed != Some(item.command) {
            self.armed = Some(item.command);
            return;
        }
        let chat_id = chat.chat_id;
        let _ = tx.send(Action::HideChatActions);
        let _ = tx.send(run_action(item.command, chat_id));
    }

    /// The chat list keys bound to `command`, e.g. `m` to mute.
    fn chat_list_keys(&self, command: ChatCommand) -> Vec<Event> {
        let mut keys = self
            .app_context
            .keymap_config()
            .get_key_of_single_action(ComponentName::ChatList, Action::SelectedChat(command));
        // The shortest first: `y` before `Ctrl+c`
        keys.sort_by_key(|key| {
            let key = key.to_string();
            (key.chars().count(), key)
        });
        keys
    }

    #[cfg(test)]
    fn labels(&self) -> Vec<&'static str> {
        self.items.iter().map(|item| item.label).collect()
    }
}

impl HandleFocus for ChatActions {
    fn focus(&mut self) {
        self.focused = true;
    }

    fn unfocus(&mut self) {
        self.focused = false;
    }
}

impl Component for ChatActions {
    fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> io::Result<()> {
        self.action_tx = Some(tx);
        Ok(())
    }

    fn update(&mut self, action: Action) {
        match action {
            Action::ShowChatActionsFor(chat_id, armed) => self.show(chat_id, armed),
            Action::HideChatActions => {
                self.chat = None;
                self.armed = None;
            }
            Action::ChatActionsPrevious => self.move_selection(false),
            Action::ChatActionsNext => self.move_selection(true),
            Action::ChatActionsConfirm => self.activate(self.selected),
            // The chat list key of an action runs it directly
            Action::Key(key, modifiers) if self.chat.is_some() => {
                let event = Event::Key(key, modifiers.into());
                if let Some(index) = self
                    .items
                    .iter()
                    .position(|item| self.chat_list_keys(item.command).contains(&event))
                {
                    if index != self.selected {
                        self.armed = None;
                    }
                    self.selected = index;
                    self.activate(index);
                }
            }
            _ => {}
        }
    }

    fn handle_mouse_events(&mut self, mouse: MouseEvent) -> io::Result<Option<Action>> {
        let Some((popup, offset)) = self.last_popup else {
            return Ok(None);
        };
        match mouse.kind {
            MouseEventKind::ScrollUp => {
                self.move_selection(false);
                Ok(None)
            }
            MouseEventKind::ScrollDown => {
                self.move_selection(true);
                Ok(None)
            }
            MouseEventKind::Down(MouseButton::Left) => {
                let inside = mouse.column >= popup.x
                    && mouse.column < popup.right()
                    && mouse.row >= popup.y
                    && mouse.row < popup.bottom();
                if !inside {
                    return Ok(Some(Action::HideChatActions));
                }
                let row_y = mouse.row.saturating_sub(popup.y + 1) as usize;
                if mouse.row > popup.y && mouse.row + 1 < popup.bottom() {
                    let index = offset + row_y;
                    if index < self.items.len() {
                        if self.selected == index {
                            self.activate(index);
                        } else {
                            self.selected = index;
                            self.armed = None;
                        }
                    }
                }
                Ok(None)
            }
            _ => Ok(None),
        }
    }

    fn draw(&mut self, frame: &mut Frame<'_>, area: Rect) -> io::Result<()> {
        let app_context = Arc::clone(&self.app_context);
        let theme = app_context.theme();
        if let Some(vm) = view_model::build(self, theme) {
            self.last_popup = Some(view::draw(frame, area, theme, &vm));
        }
        Ok(())
    }
}

pub mod view;
pub mod view_model;

#[cfg(test)]
mod tests;
