//! Draws the search overlay from its view model: the query box over the results.

use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph},
};

use super::view_model::SearchVm;
use crate::settings::{HighlightGroup, Theme};

/// Draws `vm` centered in `area`, at most 80 by 24, the selected result from `state`.
pub fn draw(
    frame: &mut Frame<'_>,
    area: Rect,
    theme: &Theme,
    vm: &SearchVm,
    state: &mut ListState,
) {
    let normal = theme.style(HighlightGroup::Normal);
    let overlay_w = area.width.min(80);
    let overlay_h = area.height.min(24);
    let overlay_rect = Rect::new(
        area.x + area.width.saturating_sub(overlay_w) / 2,
        area.y + area.height.saturating_sub(overlay_h) / 2,
        overlay_w,
        overlay_h,
    );
    frame.render_widget(Clear, overlay_rect);
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(4)])
        .split(overlay_rect);
    let block = Block::default()
        .borders(Borders::ALL)
        .title(vm.title.clone())
        .style(normal);
    frame.render_widget(block, overlay_rect);
    let query = Paragraph::new(vm.query.clone())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(vm.query_title.clone()),
        )
        .style(normal);
    frame.render_widget(query, chunks[0]);
    let items: Vec<ListItem<'_>> = vm
        .results
        .iter()
        .map(|result| {
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!("[{}] ", result.time),
                    theme.style(HighlightGroup::Timestamp),
                ),
                Span::raw(result.preview.clone()),
            ]))
        })
        .collect();
    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(vm.results_title.clone()),
        )
        .style(normal)
        .highlight_style(theme.style(HighlightGroup::SelectedRow))
        .repeat_highlight_symbol(true);
    frame.render_stateful_widget(list, chunks[1], state);
}

#[cfg(test)]
mod tests;
