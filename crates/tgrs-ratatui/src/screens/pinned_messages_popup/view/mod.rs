//! Draws the pinned messages popup from its view model: the heading, the message (yours on
//! the right) and the keys.

use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
};

use super::view_model::PinnedVm;
use crate::{
    settings::{HighlightGroup, Theme},
    widgets::message,
};

/// Draws `vm` over most of `area`; the popup's bounds, for the mouse.
pub fn draw(frame: &mut Frame<'_>, area: Rect, theme: &Theme, vm: &PinnedVm) -> Rect {
    let normal = theme.style(HighlightGroup::Normal);
    let popup_width = (area.width as f32 * 0.85).max(20.0).min(area.width as f32) as u16;
    let popup_height = (area.height as f32 * 0.7).max(8.0).min(area.height as f32) as u16;
    let popup_area = Rect::new(
        area.x + area.width.saturating_sub(popup_width) / 2,
        area.y + area.height.saturating_sub(popup_height) / 2,
        popup_width,
        popup_height,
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

    let wrap_width = inner.width.saturating_sub(2) as i32;
    let alignment = if vm.message.mine {
        Alignment::Right
    } else {
        Alignment::Left
    };
    let paragraph = Paragraph::new(message::render_full(&vm.message, theme, wrap_width))
        .alignment(alignment)
        .style(normal)
        .wrap(Wrap { trim: true });
    let main = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(2),
        ])
        .split(inner);
    let heading = Paragraph::new(Line::from(vec![Span::styled(
        vm.heading.clone(),
        theme.style(HighlightGroup::PaneTitle),
    )]))
    .style(normal);
    frame.render_widget(heading, main[0]);
    frame.render_widget(paragraph, main[1]);
    let hint = Line::from(vec![Span::styled(
        vm.hint.clone(),
        theme.style(HighlightGroup::Timestamp),
    )]);
    frame.render_widget(Paragraph::new(hint).alignment(Alignment::Center), main[2]);
    popup_area
}

#[cfg(test)]
mod tests;
