//! Draws the sticker picker from its view model: the tabs, a blank row, the grid and the
//! selected sticker's emoji. The screen draws the images, through a callback.

use ratatui::{
    Frame,
    layout::{Alignment, Margin, Rect},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph},
};
use unicode_width::UnicodeWidthStr;

use super::{CELL_HEIGHT, CELL_WIDTH, view_model::PickerVm};
use crate::settings::{BorderSurface, HighlightGroup, Theme};

/// The popup's widest and tallest size.
const MAX_WIDTH: u16 = 4 * 2 + 6 * CELL_WIDTH;
const MAX_HEIGHT: u16 = 6 + 4 * CELL_HEIGHT;
/// Between two tabs.
const SEPARATOR: &str = " · ";

/// Where the picker's parts go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// The popup, borders included.
    pub popup: Rect,
    /// The rest; none when the popup is too short for them.
    pub parts: Option<Parts>,
}

/// Where the picker's parts go inside its borders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parts {
    /// The tabs' row.
    pub tabs: Rect,
    /// Each shown tab's columns, from and to, and its index.
    pub tab_ranges: Vec<(u16, u16, usize)>,
    /// The grid's area.
    pub grid: Rect,
    /// Where the grid, centered, starts.
    pub grid_left: u16,
    /// Stickers per grid row.
    pub columns: usize,
    /// Grid rows shown.
    pub rows: usize,
    /// The footer's row.
    pub footer: Rect,
}

/// Where `vm`'s parts go, centered in `area`.
pub fn layout(area: Rect, vm: &PickerVm) -> Layout {
    let width = MAX_WIDTH.min(area.width);
    let height = MAX_HEIGHT.min(area.height);
    let popup = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    // Inside the borders, with a column of padding on both sides, like concord's modals
    let inner = Block::new()
        .borders(Borders::ALL)
        .inner(popup)
        .inner(Margin::new(1, 0));
    if inner.height < 3 {
        return Layout { popup, parts: None };
    }
    // Tabs, a blank row, the grid, and the selected sticker's emoji
    let tabs = Rect::new(inner.x, inner.y, inner.width, 1);
    let grid = Rect::new(
        inner.x,
        inner.y + 2,
        inner.width,
        inner.height.saturating_sub(3),
    );
    let first = first_tab(vm, usize::from(inner.width));
    let mut tab_ranges = Vec::new();
    let mut x = tabs.x + if first > 0 { 2 } else { 0 };
    for (index, title) in vm.tabs.iter().enumerate().skip(first) {
        if index > first {
            x = x.saturating_add(SEPARATOR.width() as u16);
        }
        let end = x.saturating_add(title.width() as u16).min(tabs.right());
        tab_ranges.push((x, end, index));
        x = end;
    }
    let columns = usize::from((grid.width / CELL_WIDTH).max(1));
    // Center the grid in the popup
    let grid_left = grid.x + (grid.width - (columns as u16 * CELL_WIDTH).min(grid.width)) / 2;
    Layout {
        popup,
        parts: Some(Parts {
            tabs,
            tab_ranges,
            grid,
            grid_left,
            columns,
            rows: usize::from(grid.height / CELL_HEIGHT),
            footer: Rect::new(inner.x, inner.bottom() - 1, inner.width, 1),
        }),
    }
}

/// The first tab shown: tabs on the left are dropped until the current one fits `width`.
fn first_tab(vm: &PickerVm, width: usize) -> usize {
    let mut first = 0;
    while first < vm.current_tab {
        let used: usize = vm.tabs[first..=vm.current_tab]
            .iter()
            .map(|title| title.width() + SEPARATOR.width())
            .sum();
        if used <= width {
            break;
        }
        first += 1;
    }
    first
}

/// The tabs on one line of `width` columns, scrolled to show the current one.
fn tabs_line(vm: &PickerVm, theme: &Theme, width: usize) -> Line<'static> {
    let first = first_tab(vm, width);
    let mut spans = Vec::new();
    if first > 0 {
        spans.push(Span::styled("‹ ", theme.style(HighlightGroup::Muted)));
    }
    for (index, title) in vm.tabs.iter().enumerate().skip(first) {
        if index > first {
            spans.push(Span::styled(
                SEPARATOR,
                theme.style(HighlightGroup::Decoration),
            ));
        }
        let group = if index == vm.current_tab {
            HighlightGroup::SelectedRow
        } else {
            HighlightGroup::Muted
        };
        spans.push(Span::styled(title.clone(), theme.style(group)));
    }
    Line::from(spans)
}

/// Draws `vm` in `layout`, the grid from its row `scroll_row`. `draw_image` draws a
/// sticker's image (by its index) inside its cell, and says whether it could; the
/// sticker's emoji is drawn otherwise.
pub fn draw(
    frame: &mut Frame<'_>,
    theme: &Theme,
    vm: &PickerVm,
    layout: &Layout,
    scroll_row: usize,
    draw_image: &mut dyn FnMut(&mut Frame<'_>, usize, Rect) -> bool,
) {
    let popup = layout.popup;
    frame.render_widget(Clear, popup);
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(theme.border_type(BorderSurface::Modal))
        .border_style(theme.style(HighlightGroup::ModalBorder))
        .title(Span::styled(
            vm.title.clone(),
            theme.style(HighlightGroup::ModalTitle),
        ))
        .style(theme.style(HighlightGroup::Normal));
    frame.render_widget(block, popup);
    let Some(parts) = &layout.parts else {
        return;
    };
    frame.render_widget(
        Paragraph::new(tabs_line(vm, theme, usize::from(parts.tabs.width))),
        parts.tabs,
    );
    let grid = parts.grid;
    if let Some(placeholder) = &vm.placeholder {
        frame.render_widget(
            Paragraph::new(placeholder.clone())
                .style(theme.style(HighlightGroup::Placeholder))
                .alignment(Alignment::Center),
            Rect::new(grid.x, grid.y + grid.height / 2, grid.width, 1),
        );
        return;
    }
    for row in 0..parts.rows {
        for column in 0..parts.columns {
            let index = (scroll_row + row) * parts.columns + column;
            let Some(emoji) = vm.stickers.get(index) else {
                break;
            };
            let cell = Rect::new(
                parts.grid_left + column as u16 * CELL_WIDTH,
                grid.y + row as u16 * CELL_HEIGHT,
                CELL_WIDTH.min(grid.width),
                CELL_HEIGHT,
            );
            if index == vm.selected {
                frame.render_widget(
                    Block::new()
                        .borders(Borders::ALL)
                        .border_type(theme.border_type(BorderSurface::Modal))
                        .border_style(theme.style(HighlightGroup::FocusedPaneBorder)),
                    cell,
                );
            }
            let inner = cell.inner(Margin::new(1, 1));
            if !draw_image(frame, index, inner) {
                // No image (yet): the sticker's emoji
                let middle = Rect::new(inner.x, inner.y + inner.height / 2, inner.width, 1);
                frame.render_widget(
                    Paragraph::new(emoji.clone()).alignment(Alignment::Center),
                    middle,
                );
            }
        }
    }
    if let Some((emoji, position)) = &vm.footer {
        let footer_line = Line::from(vec![
            Span::raw(emoji.clone()),
            Span::styled(position.clone(), theme.style(HighlightGroup::Muted)),
        ]);
        frame.render_widget(
            Paragraph::new(footer_line).alignment(Alignment::Center),
            parts.footer,
        );
    }
}

#[cfg(test)]
mod tests;
