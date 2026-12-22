//! Popup reporting a chat or a message to Telegram's moderators, step by
//! step as Telegram asks: a reason (maybe narrowed down a few times), then
//! maybe a comment.
//!
//! ```text
//! ┌ Report Ferris ─────────────────────────────┐
//! │ ▸ Spam                                     │
//! │   Violence                                 │
//! │   Other                                    │
//! └────────────────────────────────────────────┘
//! ```

use crate::{
    app::action::Action,
    app::context::AppContext,
    ui::component_traits::{Component, HandleFocus},
    ui::text_input::TextInput,
};
use crossterm::event::{KeyCode, MouseButton, MouseEvent, MouseEventKind};
use ratatui::{Frame, layout::Rect};
use std::{io, sync::Arc};
use tgrs_app::bridge::ReportRequest;
use tgrs_core::model::{ReportOption, ReportStep};
use tokio::sync::mpsc::UnboundedSender;

/// Told when Telegram wants messages along with a chat report.
pub const NEEDS_MESSAGES: &str =
    "This chat can only be reported with its messages: select one in the chat and report it.";

/// Where the report stands.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Stage {
    /// Waiting for Telegram.
    Sending,
    Choose {
        title: String,
        options: Vec<ReportOption>,
        selected: usize,
    },
    Write {
        option_id: String,
        optional: bool,
        input: TextInput,
    },
    /// The report can't go on; why.
    Failed(String),
}

/// The report popup.
pub struct Report {
    app_context: Arc<AppContext>,
    name: String,
    action_tx: Option<UnboundedSender<Action>>,
    focused: bool,
    /// The chat and the messages reported, while the popup is shown.
    target: Option<(i64, Vec<i64>)>,
    stage: Stage,
    /// Popup bounds and first visible row from the most recent draw.
    last_popup: Option<(Rect, usize)>,
}

impl Report {
    /// The report popup, closed, reading `app_context`.
    pub fn new(app_context: Arc<AppContext>) -> Self {
        Report {
            app_context,
            name: String::new(),
            action_tx: None,
            focused: false,
            target: None,
            stage: Stage::Sending,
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

    /// Sends the next step of the report and waits for Telegram's answer.
    fn send_step(&mut self, option_id: String, text: String) {
        let Some((chat_id, message_ids)) = self.target.clone() else {
            return;
        };
        self.stage = Stage::Sending;
        self.send(Action::SendReport(ReportRequest {
            chat_id,
            message_ids,
            option_id,
            text,
        }));
    }

    fn show(&mut self, chat_id: i64, message_ids: Vec<i64>) {
        self.target = Some((chat_id, message_ids));
        self.send_step(String::new(), String::new());
    }

    fn stepped(&mut self, step: ReportStep) {
        self.stage = match step {
            ReportStep::ChooseOption { title, options } => Stage::Choose {
                title,
                options,
                selected: 0,
            },
            ReportStep::WriteText {
                option_id,
                optional,
            } => Stage::Write {
                option_id,
                optional,
                input: TextInput::default(),
            },
            ReportStep::NeedsMessages => Stage::Failed(NEEDS_MESSAGES.to_owned()),
            ReportStep::Done => {
                self.send(Action::HideReport);
                return;
            }
        };
    }

    fn move_selection(&mut self, forward: bool) {
        if let Stage::Choose {
            options, selected, ..
        } = &mut self.stage
        {
            let len = options.len();
            if len > 0 {
                *selected = if forward {
                    (*selected + 1) % len
                } else {
                    (*selected + len - 1) % len
                };
            }
        }
    }

    /// Picks the highlighted reason, or sends the comment.
    fn confirm(&mut self) {
        match &self.stage {
            Stage::Choose {
                options, selected, ..
            } => {
                if let Some(option) = options.get(*selected) {
                    let option_id = option.id.clone();
                    self.send_step(option_id, String::new());
                }
            }
            Stage::Write {
                option_id,
                optional,
                input,
            } => {
                let text = input.text().trim().to_owned();
                if text.is_empty() && !optional {
                    return;
                }
                let option_id = option_id.clone();
                self.send_step(option_id, text);
            }
            Stage::Sending | Stage::Failed(_) => {}
        }
    }
}

impl HandleFocus for Report {
    fn focus(&mut self) {
        self.focused = true;
    }

    fn unfocus(&mut self) {
        self.focused = false;
    }
}

impl Component for Report {
    fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> io::Result<()> {
        self.action_tx = Some(tx);
        Ok(())
    }

    fn update(&mut self, action: Action) {
        match action {
            Action::ShowReport(chat_id, message_ids) => self.show(chat_id, message_ids),
            Action::HideReport => {
                self.target = None;
                self.stage = Stage::Sending;
            }
            Action::ReportStepped(step) if self.target.is_some() => self.stepped(step),
            Action::ReportFailed(message) if self.target.is_some() => {
                self.stage = Stage::Failed(message);
            }
            Action::ReportNext => self.move_selection(true),
            Action::ReportPrevious => self.move_selection(false),
            Action::ReportConfirm => self.confirm(),
            Action::Key(key, modifiers) => match &mut self.stage {
                Stage::Write { input, .. } => {
                    input.handle_key(key, modifiers);
                }
                Stage::Choose { options, .. } => match key {
                    KeyCode::Char('j') => self.move_selection(true),
                    KeyCode::Char('k') => self.move_selection(false),
                    // 1-9 pick a reason directly
                    KeyCode::Char(c @ '1'..='9') => {
                        let index = usize::from(c as u8 - b'1');
                        if let Some(option) = options.get(index) {
                            let option_id = option.id.clone();
                            self.send_step(option_id, String::new());
                        }
                    }
                    _ => {}
                },
                _ => {}
            },
            Action::Paste(text) => {
                if let Stage::Write { input, .. } = &mut self.stage {
                    input.insert(&text);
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
            MouseEventKind::ScrollUp => self.move_selection(false),
            MouseEventKind::ScrollDown => self.move_selection(true),
            MouseEventKind::Down(MouseButton::Left) => {
                let inside = mouse.column >= popup.x
                    && mouse.column < popup.right()
                    && mouse.row >= popup.y
                    && mouse.row < popup.bottom();
                if !inside {
                    return Ok(Some(Action::HideReport));
                }
                if let Stage::Choose {
                    options, selected, ..
                } = &mut self.stage
                    && mouse.row > popup.y
                    && mouse.row + 1 < popup.bottom()
                {
                    let index = offset + usize::from(mouse.row - popup.y - 1);
                    if index < options.len() {
                        if *selected == index {
                            self.confirm();
                        } else {
                            *selected = index;
                        }
                    }
                }
            }
            _ => {}
        }
        Ok(None)
    }

    fn draw(&mut self, frame: &mut Frame<'_>, area: Rect) -> io::Result<()> {
        if let Some(vm) = view_model::build(self) {
            self.last_popup = Some(view::draw(frame, area, self.app_context.theme(), &vm));
        }
        Ok(())
    }
}

pub mod view;
pub mod view_model;

#[cfg(test)]
mod tests;
