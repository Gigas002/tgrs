//! Draws the chat list from its view model.

use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Position, Rect},
    widgets::{ListState, Paragraph},
};
use tgrs_ratatui_ui::atoms::pane;

use super::view_model::ChatListVm;
use crate::{settings::Theme, widgets::list_row};

/// The list's part of `area` and the search bar's, while searching.
fn areas(area: Rect, searching: bool) -> (Rect, Option<Rect>) {
    if searching {
        let layout = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(3), Constraint::Fill(1)])
            .split(area);
        (layout[1], Some(layout[0]))
    } else {
        (area, None)
    }
}

/// Where the rows go in `area`, `searching` or not.
pub fn rows_area(area: Rect, theme: &Theme, searching: bool) -> Rect {
    let (list, _) = areas(area, searching);
    pane::list_block(theme, "", false).inner(list)
}

/// Draws `vm` in `area`, the list scrolled by `state`; where the rows go, for the mouse.
pub fn draw(
    frame: &mut Frame<'_>,
    area: Rect,
    theme: &Theme,
    vm: &ChatListVm,
    state: &mut ListState,
) -> Rect {
    let (list_area, search_area) = areas(area, vm.search.is_some());
    if let (Some(search), Some(rect)) = (&vm.search, search_area) {
        let block = pane::block(theme, pane::title(&search.title), vm.list.focused);
        frame.render_widget(Paragraph::new(search.text.clone()).block(block), rect);
        if vm.list.focused {
            frame.set_cursor_position(Position {
                x: rect.x + search.cursor as u16 + 1,
                y: rect.y + 1,
            });
        }
    }
    list_row::render_pane(frame, list_area, theme, &vm.list, state)
}

#[cfg(test)]
mod tests;
