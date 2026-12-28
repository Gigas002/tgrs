//! The title bar: the program and its version, then who is signed in, unless the theme lists
//! something else.
//!
//! ```text
//!  tgrs - v0.2.0  Connected as Ferris
//! ```

use {
    crate::{
        app::action::Action,
        app::context::AppContext,
        screens::bar::Bar,
        ui::component_traits::{Component, HandleFocus},
    },
    crossterm::event::MouseEvent,
    ratatui::layout::Rect,
    std::{io, sync::Arc},
    tokio::sync::mpsc,
};

/// `TitleBar` is a struct that represents a title bar.
/// It is responsible for managing the layout and rendering of the title bar.
pub struct TitleBar {
    /// The application configuration.
    app_context: Arc<AppContext>,
    /// The name of the `TitleBar`.
    name: String,
    /// An unbounded sender that send action for processing.
    command_tx: Option<mpsc::UnboundedSender<Action>>,
    /// Indicates whether the `TitleBar` is focused or not.
    focused: bool,
    /// What it shows.
    bar: Bar,
}
/// Implementation of `TitleBar` struct.
impl TitleBar {
    /// The title bar, reading `app_context`.
    pub fn new(app_context: Arc<AppContext>) -> Self {
        let command_tx = None;
        let name = "".to_string();
        let focused = false;

        TitleBar {
            app_context,
            command_tx,
            name,
            focused,
            bar: Bar::default(),
        }
    }
    /// Set the name of the `TitleBar`.
    ///
    /// # Arguments
    /// * `name` - The name of the `TitleBar`.
    ///
    /// # Returns
    /// * `Self` - The modified instance of the `TitleBar`.
    pub fn with_name(mut self, name: impl AsRef<str>) -> Self {
        self.name = name.as_ref().to_string();
        self
    }
}

/// Implement the `HandleFocus` trait for the `TitleBar` struct.
/// This trait allows the `TitleBar` to be focused or unfocused.
impl HandleFocus for TitleBar {
    /// Set the `focused` flag for the `TitleBar`.
    fn focus(&mut self) {
        self.focused = true;
    }
    /// Set the `focused` flag for the `TitleBar`.
    fn unfocus(&mut self) {
        self.focused = false;
    }
}

/// Implement the `Component` trait for the `TitleBar` struct.
impl Component for TitleBar {
    fn register_action_handler(&mut self, tx: mpsc::UnboundedSender<Action>) -> io::Result<()> {
        self.command_tx = Some(tx);
        Ok(())
    }

    fn handle_mouse_events(&mut self, mouse: MouseEvent) -> io::Result<Option<Action>> {
        self.bar.click(&self.app_context, mouse);
        Ok(None)
    }

    /// One line like concord's header: ` tgrs - v1.2.3 ` and who is logged in.
    fn draw(&mut self, frame: &mut ratatui::Frame<'_>, area: Rect) -> io::Result<()> {
        let items = &self.app_context.look().title_items;
        self.bar.draw(frame, area, &self.app_context, items);
        Ok(())
    }
}
