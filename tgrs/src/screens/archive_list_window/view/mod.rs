//! Draws the archive pane from its view model.

use ratatui::{Frame, layout::Rect, widgets::ListState};

use crate::{
    settings::Theme,
    widgets::list_row::{self, PaneProps},
};

/// Draws `vm` in `area`, scrolled by `state`; where the rows go, for the mouse.
pub fn draw(
    frame: &mut Frame<'_>,
    area: Rect,
    theme: &Theme,
    vm: &PaneProps,
    state: &mut ListState,
) -> Rect {
    list_row::render_pane(frame, area, theme, vm, state)
}

#[cfg(test)]
mod tests;
