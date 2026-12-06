use crate::{
    app::action::Action,
    app::context::AppContext,
    ui::component_traits::{Component, HandleFocus},
    ui::mouse::{self, MouseHit},
};
use crossterm::event::{KeyCode, MouseEvent};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph},
};
use tgrs_tui_ui::molecules::explorer::{Explorer, Key};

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
    attached: usize,
    /// Where the popup was drawn, for mouse clicks.
    last_popup: Option<Rect>,
}

impl FileUploadExplorer {
    /// The file explorer, closed, reading `app_context`.
    pub fn new(app_context: Arc<AppContext>) -> Self {
        let home_dir = app_context.dirs().home.clone();
        // Like ratatui-explorer, which tgrs used directly: a working directory that can't
        // be read either is a bug of the start-up, not an input
        let explorer = Explorer::new(home_dir, app_context.theme())
            .expect("the working directory can be read");

        FileUploadExplorer {
            app_context,
            name: "".to_string(),
            action_tx: None,
            focused: false,
            visible: false,
            explorer,
            attached: 0,
            last_popup: None,
        }
    }

    /// Sets the name it is known by in logs.
    pub fn with_name(mut self, name: impl AsRef<str>) -> Self {
        self.name = name.as_ref().to_string();
        self
    }

    fn current_selected_label(&self) -> String {
        let f = self.explorer.current();
        if f.is_dir {
            format!("Selected: {} (dir)", f.name)
        } else {
            format!("Selected: {} (file)", f.name)
        }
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
                self.attached = 0;

                self.explorer.set_theme(self.app_context.theme());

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
                                    let _ = tx.send(Action::StatusMessage(format!(
                                        "Uploading: {}",
                                        filename
                                    )));
                                    let _ = tx.send(Action::UploadFile(path));
                                    let _ = tx.send(Action::HideFileUploadExplorer);
                                }
                            } else if let Some(tx) = self.action_tx.as_ref() {
                                let _ = tx.send(Action::StatusMessage(format!(
                                    "Selected path is not a file: {}",
                                    filename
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
                            self.attached += 1;
                            Some(Action::AttachFile(current.path.display().to_string()))
                        } else {
                            Some(Action::StatusMessage(format!(
                                "Selected path is not a file: {}",
                                current.name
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
        if !self.visible {
            return Ok(());
        }

        // Theme can change while the app runs; title callbacks read fresh styles each paint,
        // but list/block colors are snapshotted in Theme — refresh each draw when visible.
        self.explorer.set_theme(self.app_context.theme());

        // Centered overlay.
        let popup_w = area.width.min(100);
        let popup_h = area.height.min(28);
        let popup_x = area.x + area.width.saturating_sub(popup_w) / 2;
        let popup_y = area.y + area.height.saturating_sub(popup_h) / 2;
        let popup_area = Rect::new(popup_x, popup_y, popup_w, popup_h);

        frame.render_widget(Clear, popup_area);
        self.last_popup = Some(popup_area);

        let block = Block::new()
            .borders(Borders::ALL)
            .title("File Upload")
            .title_alignment(Alignment::Center)
            .border_style(self.app_context.style_border_component_focused())
            .style(self.app_context.style_chat());

        let inner = block.inner(popup_area);
        frame.render_widget(block, popup_area);

        // Split: explorer + instructions footer.
        let instructions_height = 3;
        let layout = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(3), Constraint::Length(instructions_height)])
            .split(inner);

        self.explorer.render(frame, layout[0]);

        let selected_label = self.current_selected_label();
        let hint = vec![Line::from(vec![
            Span::styled(selected_label, self.app_context.style_timestamp()),
            Span::raw("  "),
            Span::styled(
                match self.attached {
                    0 => "Enter=upload  a=attach more  Esc/q=cancel".to_owned(),
                    n => format!("Enter=upload with the {n} attached  a=attach more  Esc/q=close"),
                },
                self.app_context.style_timestamp(),
            ),
        ])];

        let instructions_area = layout[1];
        frame.render_widget(
            Paragraph::new(hint)
                .style(self.app_context.style_chat())
                .alignment(Alignment::Center),
            instructions_area,
        );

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

#[cfg(test)]
mod tests;
