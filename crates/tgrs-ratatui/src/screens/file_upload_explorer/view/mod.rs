//! Draws the file explorer: the frame, the explorer molecule inside it, and the selection
//! and keys under it.

use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph},
};
use tgrs_ratatui_ui::molecules::explorer::Explorer;

use super::view_model::ExplorerVm;
use crate::settings::{HighlightGroup, Theme};

/// Draws `vm` around `explorer`, centered in `area`, at most 100 by 28; the popup's bounds.
pub fn draw(
    frame: &mut Frame<'_>,
    area: Rect,
    theme: &Theme,
    vm: &ExplorerVm,
    explorer: &Explorer,
) -> Rect {
    let normal = theme.style(HighlightGroup::Normal);
    let note = theme.style(HighlightGroup::Timestamp);
    let popup_w = area.width.min(100);
    let popup_h = area.height.min(28);
    let popup_area = Rect::new(
        area.x + area.width.saturating_sub(popup_w) / 2,
        area.y + area.height.saturating_sub(popup_h) / 2,
        popup_w,
        popup_h,
    );
    frame.render_widget(Clear, popup_area);
    let block = Block::new()
        .borders(Borders::ALL)
        .title(vm.title.clone())
        .title_alignment(Alignment::Center)
        .border_style(theme.style(HighlightGroup::FocusedPaneBorder))
        .style(normal);
    let inner = block.inner(popup_area);
    frame.render_widget(block, popup_area);
    // The explorer over three rows of instructions
    let layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(3), Constraint::Length(3)])
        .split(inner);
    explorer.render(frame, layout[0]);
    let hint = Line::from(vec![
        Span::styled(vm.selected.clone(), note),
        Span::raw("  "),
        Span::styled(vm.hint.clone(), note),
    ]);
    frame.render_widget(
        Paragraph::new(hint)
            .style(normal)
            .alignment(Alignment::Center),
        layout[1],
    );
    popup_area
}

#[cfg(test)]
mod tests;
