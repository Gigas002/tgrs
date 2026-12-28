//! The file explorer: browse from your home directory and send the file under the cursor,
//! or attach several with `a` and send them together.
//!
//! ```text
//! ┌──────────────── File Upload ────────────────┐
//! │ /home/you                                   │
//! │ ../                                         │
//! │ Documents/                                  │
//! │ photo.jpg                                   │
//! │                                             │
//! │ Selected: photo.jpg (file)  Enter=upload  … │
//! └─────────────────────────────────────────────┘
//! ```

use crate::{
    app::action::Action,
    app::context::AppContext,
    ui::component_traits::{Component, HandleFocus},
    ui::mouse::{self, MouseHit},
};
use crossterm::event::{KeyCode, MouseEvent};
use ratatui::{Frame, layout::Rect};
use tgrs_app::session::Action as SessionAction;
use tgrs_i18n::t;
use tgrs_ratatui_ui::molecules::explorer::{Explorer, Key};

use crate::app::action::Modifiers;
use std::sync::Arc;
use tokio::sync::mpsc::UnboundedSender;

/// Popup component that lets the user browse the filesystem and upload the selected file.
pub struct FileUploadExplorer {
    app_context: Arc<AppContext>,
    name: String,
    action_tx: Option<UnboundedSender<Action>>,
    focused: bool,
    visible: bool,
    explorer: Explorer,
    /// Files attached with `a` since the explorer opened, sent together.
    attached: Vec<String>,
    /// Where the popup was drawn, for mouse clicks.
    last_popup: Option<Rect>,
}

impl FileUploadExplorer {
    /// The file explorer, closed, reading `app_context`.
    pub fn new(app_context: Arc<AppContext>) -> Self {
        let home_dir = app_context.dirs().home.clone();
        // Like ratatui-explorer, which tgrs used directly: a working directory that can't
        // be read either is a bug of the start-up, not an input
        let explorer = Explorer::new(home_dir, &app_context.look().theme, |count| {
            t!("tui-explorer-entries", count = count)
        })
        .expect("the working directory can be read");

        FileUploadExplorer {
            app_context,
            name: "".to_string(),
            action_tx: None,
            focused: false,
            visible: false,
            explorer,
            attached: Vec::new(),
            last_popup: None,
        }
    }

    /// Sets the name it is known by in logs.
    pub fn with_name(mut self, name: impl AsRef<str>) -> Self {
        self.name = name.as_ref().to_string();
        self
    }
}

impl HandleFocus for FileUploadExplorer {
    fn focus(&mut self) {
        self.focused = true;
    }

    fn unfocus(&mut self) {
        self.focused = false;
    }
}

impl Component for FileUploadExplorer {
    fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> std::io::Result<()> {
        self.action_tx = Some(tx);
        Ok(())
    }

    fn update(&mut self, action: Action) {
        match action {
            Action::ShowFileUploadExplorer => {
                self.visible = true;
                self.focused = true;
                self.attached.clear();

                self.explorer.set_theme(&self.app_context.look().theme);

                // Reset browsing location when the popup is opened.
                let home_dir = self.app_context.dirs().home.clone();
                let _ = self.explorer.set_cwd(home_dir);
            }
            Action::HideFileUploadExplorer => {
                self.visible = false;
                self.last_popup = None;
            }
            Action::Key(key_code, modifiers) => {
                if !self.visible || !self.focused {
                    return;
                }

                // Ratatui-explorer doesn't treat Enter as "select", so we map it here:
                // - If current selection is a directory: enter it.
                // - If current selection is a file: upload it.
                match key_code {
                    KeyCode::Enter => {
                        let current = self.explorer.current();
                        if current.is_dir {
                            let _ = self.explorer.handle(Key::Right);
                        } else {
                            let path = current.path.display().to_string();
                            let filename = current.name.clone();

                            // Best-effort quick validation before handing it to TDLib.
                            if current.path.is_file() {
                                if let Some(tx) = self.action_tx.as_ref() {
                                    let mut paths = std::mem::take(&mut self.attached);
                                    if !paths.contains(&path) {
                                        paths.push(path);
                                    }
                                    let _ = tx.send(Action::HideFileUploadExplorer);
                                    let _ =
                                        tx.send(Action::Session(SessionAction::DropFiles(paths)));
                                }
                            } else if let Some(tx) = self.action_tx.as_ref() {
                                let _ = tx.send(Action::StatusMessage(t!(
                                    "tui-explorer-not-a-file",
                                    name = filename
                                )));
                            }
                        }
                    }
                    // Attach and keep browsing, to send several files together
                    KeyCode::Char('a') => {
                        let current = self.explorer.current();
                        let message = if current.is_dir {
                            None
                        } else if current.path.is_file() {
                            let path = current.path.display().to_string();
                            if !self.attached.contains(&path) {
                                self.attached.push(path);
                            }
                            Some(Action::StatusMessage(t!(
                                "tui-explorer-attached",
                                name = current.name
                            )))
                        } else {
                            Some(Action::StatusMessage(t!(
                                "tui-explorer-not-a-file",
                                name = current.name
                            )))
                        };
                        if let (Some(tx), Some(message)) = (self.action_tx.as_ref(), message) {
                            let _ = tx.send(message);
                        }
                    }
                    KeyCode::Esc | KeyCode::Char('q') => {
                        if let Some(tx) = self.action_tx.as_ref() {
                            let _ = tx.send(Action::HideFileUploadExplorer);
                        }
                    }
                    _ => {
                        if let Some(key) = explorer_key(key_code, modifiers) {
                            let _ = self.explorer.handle(key);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// The wheel moves through the files; a click outside closes.
    fn handle_mouse_events(&mut self, mouse: MouseEvent) -> std::io::Result<Option<Action>> {
        let Some(popup) = self.last_popup else {
            return Ok(None);
        };
        match mouse::list_hit(mouse, popup, 0) {
            MouseHit::Previous => self.explorer.handle(Key::Up)?,
            MouseHit::Next => self.explorer.handle(Key::Down)?,
            MouseHit::Outside => return Ok(Some(Action::HideFileUploadExplorer)),
            MouseHit::Line(_) | MouseHit::None => {}
        }
        Ok(None)
    }

    fn draw(&mut self, frame: &mut Frame<'_>, area: Rect) -> std::io::Result<()> {
        let Some(vm) = view_model::build(self) else {
            return Ok(());
        };
        // The theme can change while the app runs; the explorer keeps a copy of its styles
        self.explorer.set_theme(&self.app_context.look().theme);
        self.last_popup = Some(view::draw(
            frame,
            area,
            &self.app_context.look().theme,
            &vm,
            &self.explorer,
        ));
        Ok(())
    }
}

/// What a key does in the explorer, as ratatui-explorer maps a terminal's keys.
fn explorer_key(code: KeyCode, modifiers: Modifiers) -> Option<Key> {
    Some(match code {
        KeyCode::Char('j') | KeyCode::Down => Key::Down,
        KeyCode::Char('k') | KeyCode::Up => Key::Up,
        KeyCode::Left | KeyCode::Backspace => Key::Left,
        KeyCode::Char('h') if modifiers.control => Key::ToggleHidden,
        KeyCode::Char('h') => Key::Left,
        KeyCode::Char('l') | KeyCode::Right | KeyCode::Enter => Key::Right,
        KeyCode::Home => Key::Home,
        KeyCode::End => Key::End,
        KeyCode::PageUp => Key::PageUp,
        KeyCode::PageDown => Key::PageDown,
        _ => return None,
    })
}

pub mod view;
pub mod view_model;

#[cfg(test)]
mod tests;
