use crate::{
    app::action::Action,
    app::context::AppContext,
    app::error::AppError,
    app::event::Event,
    screens::{core_window::CoreWindow, status_bar::StatusBar, title_bar::TitleBar},
    ui::component_name::ComponentName,
    ui::{SMALL_AREA_HEIGHT, SMALL_AREA_WIDTH, component_traits::Component},
};
use ratatui::layout::{Constraint, Layout, Rect};
use std::{collections::HashMap, sync::Arc};
use tgrs_app::theme::panels::{Panel, Side};
use tokio::sync::mpsc::UnboundedSender;

/// `Tui` is a struct that represents the main user interface for the
/// application. It is responsible for managing the layout and rendering of all
/// the components. It also handles the distribution of events and actions to
/// the appropriate components.
pub struct Tui {
    /// The application configuration.
    app_context: Arc<AppContext>,
    /// An optional unbounded sender that can send actions to be processed.
    action_tx: Option<UnboundedSender<Action>>,
    /// A hashmap of components that make up the user interface.
    components: HashMap<ComponentName, Box<dyn Component>>,
}
/// Implement the `Tui` struct.
impl Tui {
    /// Create a new instance of the `Tui` struct.
    ///
    /// # Arguments
    /// * `app_context` - An Arc wrapped AppContext struct.
    ///
    /// # Returns
    /// * `Self` - The new instance of the `Tui` struct.
    pub fn new(app_context: Arc<AppContext>) -> Self {
        let components_iter: Vec<(ComponentName, Box<dyn Component>)> = vec![
            (
                ComponentName::TitleBar,
                TitleBar::new(Arc::clone(&app_context))
                    .with_name("Tgrs")
                    .new_boxed(),
            ),
            (
                ComponentName::CoreWindow,
                CoreWindow::new(Arc::clone(&app_context))
                    .with_name("Core Window")
                    .new_boxed(),
            ),
            (
                ComponentName::StatusBar,
                StatusBar::new(Arc::clone(&app_context))
                    .with_name("Status Bar")
                    .new_boxed(),
            ),
        ];
        let action_tx = None;
        let components: HashMap<ComponentName, Box<dyn Component>> =
            components_iter.into_iter().collect();

        Tui {
            action_tx,
            components,
            app_context,
        }
    }
    /// Register an action handler that can send actions for processing if
    /// necessary.
    ///
    /// # Arguments
    /// * `tx` - An unbounded sender that can send actions.
    ///
    /// # Returns
    ///
    /// * `Result<()>` - An Ok result or an error.
    pub fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> Result<(), AppError> {
        self.action_tx = Some(tx.clone());
        self.components
            .iter_mut()
            .try_for_each(|(_, component)| component.register_action_handler(tx.clone()))?;
        Ok(())
    }
    /// Handle incoming events and produce actions if necessary.
    ///
    /// # Arguments
    /// * `event` - An optional event to be processed.
    ///
    /// # Returns
    ///
    /// * `Result<Option<Action>>` - An action to be processed or none.
    pub fn handle_events(&mut self, event: Option<Event>) -> Result<Option<Action>, AppError> {
        // A popup keeps the mouse
        let focused = self.app_context.focused_component();
        if let Some(Event::Mouse(mouse)) = event
            && !focused.is_some_and(|focused| focused.is_popup())
        {
            for bar in [ComponentName::TitleBar, ComponentName::StatusBar] {
                if let Some(bar) = self.components.get_mut(&bar) {
                    bar.handle_mouse_events(mouse)?;
                }
            }
        }
        self.components
            .get_mut(&ComponentName::CoreWindow)
            .unwrap()
            .handle_events(event)
    }
    /// Update the state of the component based on a received action.
    ///
    /// # Arguments
    ///
    /// * `action` - An action that may modify the state of the component.
    pub fn update(&mut self, action: Action) {
        // We can not send the action only to the `CoreWindow` component because
        // the `StatusBar` component needs to know the area to render the size.
        self.components
            .iter_mut()
            .for_each(|(_, component)| component.update(action.clone()));
    }
    /// Render the user interface to the screen.
    ///
    /// # Arguments
    /// * `frame` - A mutable reference to the frame to be rendered.
    /// * `area` - A rectangular area to render the user interface within.
    ///
    /// # Returns
    /// * `Result<()>` - An Ok result or an error.
    pub fn draw(&mut self, frame: &mut ratatui::Frame<'_>, area: Rect) -> Result<(), AppError> {
        self.components
            .get_mut(&ComponentName::StatusBar)
            .unwrap()
            .update(Action::UpdateArea(area));

        if let Some(core_window) = self.component::<CoreWindow>(ComponentName::CoreWindow) {
            core_window.with_small_area(area.width < SMALL_AREA_WIDTH);
        }
        let status_bar = self.component::<StatusBar>(ComponentName::StatusBar);
        let status_shown = status_bar.is_some_and(StatusBar::is_shown);
        let look = self.app_context.look();
        let bars = Bars {
            title: look.title_bar,
            status: status_shown.then(|| look.panels.get(Panel::Status).side),
        };

        let (title, core, status) = bars.layout(area);
        for (name, area) in [
            (ComponentName::TitleBar, title),
            (ComponentName::CoreWindow, core),
            (ComponentName::StatusBar, status),
        ] {
            self.components
                .get_mut(&name)
                .unwrap_or_else(|| {
                    tracing::error!("Failed to get component: {name}");
                    panic!("Failed to get component: {name}")
                })
                .draw(frame, area)?;
        }
        Ok(())
    }

    /// The component called `name`, as the `T` it is.
    fn component<T: Component + 'static>(&mut self, name: ComponentName) -> Option<&mut T> {
        let component: &mut dyn std::any::Any = self.components.get_mut(&name)?.as_mut();
        component.downcast_mut()
    }
}

/// The side each bar is at, `None` while hidden.
struct Bars {
    title: Option<Side>,
    status: Option<Side>,
}

impl Bars {
    /// The areas of the title bar, of what is between the bars, and of the status bar, which
    /// is at the very edge when both are at one side.
    fn layout(&self, area: Rect) -> (Rect, Rect, Rect) {
        let row = |bar: Option<Side>, side| Constraint::Length(u16::from(bar == Some(side)));
        let rows = Layout::vertical([
            row(self.status, Side::Top),
            row(self.title, Side::Top),
            Constraint::Min(SMALL_AREA_HEIGHT),
            row(self.title, Side::Bottom),
            row(self.status, Side::Bottom),
        ])
        .split(area);
        let at = |bar: Option<Side>, top: usize, bottom: usize| match bar {
            Some(Side::Top) => rows[top],
            Some(_) => rows[bottom],
            None => Rect::ZERO,
        };
        (at(self.title, 1, 3), rows[2], at(self.status, 0, 4))
    }
}

#[cfg(test)]
mod tests;
