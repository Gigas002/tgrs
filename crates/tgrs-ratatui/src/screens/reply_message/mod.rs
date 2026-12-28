//! The line naming the message being replied to, over the composer.
//!
//! ```text
//! ┌ Replying to ───────────────────┐
//! │↪ The message's text            │
//! └────────────────────────────────┘
//! ```

use {
    crate::{
        app::action::Action,
        app::context::AppContext,
        ui::component_traits::{Component, HandleFocus},
    },
    ratatui::layout::Rect,
    std::{io, sync::Arc},
    tokio::sync::mpsc,
};

/// `ReplyMessage` is a struct that represents a window for replying to messages.
/// It is responsible for managing the layout and rendering of the reply message window.
pub struct ReplyMessage {
    /// The application configuration.
    app_context: Arc<AppContext>,
    /// The name of the `ReplyMessage`.
    name: String,
    /// An unbounded sender that send action for processing.
    command_tx: Option<mpsc::UnboundedSender<Action>>,
    /// Indicates whether the `ReplyMessage` is focused or not.
    focused: bool,
}
/// Implementation of `ReplyMessage` struct.
impl ReplyMessage {
    /// The reply line, reading `app_context`.
    pub fn new(app_context: Arc<AppContext>) -> Self {
        let command_tx = None;
        let name = "".to_string();
        let focused = false;
        ReplyMessage {
            app_context,
            command_tx,
            name,
            focused,
        }
    }
    /// Set the name of the `ReplyMessage`.
    ///
    /// # Arguments
    /// * `name` - The name of the `ReplyMessage`.
    ///
    /// # Returns
    /// * `Self` - The modified instance of the `ReplyMessage`.
    pub fn with_name(mut self, name: impl AsRef<str>) -> Self {
        self.name = name.as_ref().to_string();
        self
    }
}

/// Implement the `HandleFocus` trait for the `ReplyMessage` struct.
/// This trait allows the `ReplyMessage` to be focused or unfocused.
impl HandleFocus for ReplyMessage {
    /// Set the `focused` flag for the `ReplyMessage`.
    fn focus(&mut self) {
        self.focused = true;
    }
    /// Set the `focused` flag for the `ReplyMessage`.
    fn unfocus(&mut self) {
        self.focused = false;
    }
}

/// Implement the `Component` trait for the `ReplyMessage` struct.
impl Component for ReplyMessage {
    fn register_action_handler(&mut self, tx: mpsc::UnboundedSender<Action>) -> io::Result<()> {
        self.command_tx = Some(tx);
        Ok(())
    }

    fn draw(&mut self, frame: &mut ratatui::Frame<'_>, area: Rect) -> io::Result<()> {
        let reply_to = self.app_context.session().composer.reply_to.clone();
        let vm = view_model::build(&reply_to.map(|(_, quote)| quote).unwrap_or_default());
        view::draw(frame, area, &self.app_context.look().theme, &vm);
        Ok(())
    }
}

pub mod view;
pub mod view_model;
