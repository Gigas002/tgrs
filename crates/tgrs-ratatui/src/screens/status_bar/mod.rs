//! The status bar: a short message for a few seconds, otherwise the keys worth knowing
//! where the focus is, or what the theme lists.
//!
//! ```text
//!  Enter message actions · i write · Space menu · ? help · q quit
//! ```

use {
    crate::{
        app::action::Action,
        app::context::AppContext,
        screens::bar::{Bar, view_model::Piece},
        settings::HighlightGroup,
        ui::component_traits::{Component, HandleFocus},
    },
    crossterm::event::MouseEvent,
    ratatui::layout::Rect,
    std::sync::Arc,
    std::time::Instant,
    tgrs_app::theme::panels::Panel,
    tokio::sync::mpsc::UnboundedSender,
};

/// `StatusBar` is a struct that represents a status bar.
/// It is responsible for managing the layout and rendering of the status bar.
pub struct StatusBar {
    /// The application configuration.
    app_context: Arc<AppContext>,
    /// The name of the `StatusBar`.
    name: String,
    /// An unbounded sender that send action for processing.
    command_tx: Option<UnboundedSender<Action>>,
    /// Indicates whether the `StatusBar` is focused or not.
    focused: bool,
    /// Optional short status message; cleared after STATUS_MESSAGE_DURATION or on next key press.
    status_message: Option<String>,
    /// When the status message was set (for 5s auto-clear).
    status_message_set_at: Option<Instant>,
    /// The message says what went wrong.
    failed: bool,
    /// What it shows.
    bar: Bar,
}

/// How long a status message is shown before the hints come back.
const STATUS_MESSAGE_DURATION_SECS: u64 = 5;
/// Implementation of `StatusBar` struct.
impl StatusBar {
    /// Create a new instance of the `StatusBar` struct.
    ///
    /// # Arguments
    /// * `app_context` - An Arc wrapped AppContext struct.
    ///
    /// # Returns
    /// * `Self` - The new instance of the `StatusBar` struct.
    pub fn new(app_context: Arc<AppContext>) -> Self {
        let command_tx = None;
        let name = "".to_string();
        let focused = false;
        let status_message = None;
        let status_message_set_at = None;

        StatusBar {
            app_context,
            command_tx,
            name,
            focused,
            status_message,
            status_message_set_at,
            failed: false,
            bar: Bar::default(),
        }
    }

    /// Whether it is drawn now: always unless the theme hides it, else only while it says
    /// what went wrong.
    pub fn is_shown(&mut self) -> bool {
        self.expire_message();
        let visible = self.app_context.look().panels.get(Panel::Status).visible;
        visible || (self.failed && self.status_message.is_some())
    }

    /// Set the name of the `StatusBar`.
    ///
    /// # Arguments
    /// * `name` - The name of the `StatusBar`.
    ///
    /// # Returns
    /// * `Self` - The modified instance of the `StatusBar`.
    pub fn with_name(mut self, name: impl AsRef<str>) -> Self {
        self.name = name.as_ref().to_string();
        self
    }

    /// Drops the status message once it has shown for
    /// [`STATUS_MESSAGE_DURATION_SECS`] by the context's clock.
    fn expire_message(&mut self) {
        if let Some(set_at) = self.status_message_set_at
            && self.app_context.now().saturating_duration_since(set_at)
                >= std::time::Duration::from_secs(STATUS_MESSAGE_DURATION_SECS)
        {
            self.status_message = None;
            self.status_message_set_at = None;
        }
    }
}

/// Implement the `HandleFocus` trait for the `StatusBar` struct.
/// This trait allows the `StatusBar` to be focused or unfocused.
impl HandleFocus for StatusBar {
    /// Set the `focused` flag for the `StatusBar`.
    fn focus(&mut self) {
        self.focused = true;
    }
    /// Set the `focused` flag for the `StatusBar`.
    fn unfocus(&mut self) {
        self.focused = false;
    }
}

/// Implement the `Component` trait for the `ChatListWindow` struct.
impl Component for StatusBar {
    fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> std::io::Result<()> {
        self.command_tx = Some(tx);
        Ok(())
    }

    fn update(&mut self, action: Action) {
        match action {
            Action::Key(..) => {
                self.status_message = None;
                self.status_message_set_at = None;
            }
            Action::StatusMessage(ref msg) | Action::ErrorMessage(ref msg) => {
                self.failed = matches!(action, Action::ErrorMessage(_));
                self.status_message = Some(msg.clone());
                self.status_message_set_at = Some(self.app_context.now());
            }
            _ => {}
        }
    }

    fn handle_mouse_events(&mut self, mouse: MouseEvent) -> std::io::Result<Option<Action>> {
        self.bar.click(&self.app_context, mouse);
        Ok(None)
    }

    /// One line: the latest status message for a few seconds, otherwise what the theme
    /// lists, by default hints for the help and quit keys.
    fn draw(&mut self, frame: &mut ratatui::Frame<'_>, area: Rect) -> std::io::Result<()> {
        self.expire_message();
        let app_context = &self.app_context;
        if let Some(message) = &self.status_message {
            let message = Piece::text(vec![(format!(" {message}"), HighlightGroup::Info)]);
            let alone = [vec![message], Vec::new()];
            self.bar.draw_pieces(frame, area, app_context, alone);
        } else {
            let items = &app_context.look().status_items;
            self.bar.draw(frame, area, app_context, items);
        }
        Ok(())
    }
}

pub mod view_model;

#[cfg(test)]
mod tests;
