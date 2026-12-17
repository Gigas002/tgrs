//! Draws the command guide from its view model: a centered window over most of the screen,
//! its lines wrapped and scrolled.

use ratatui::{
    Frame,
    layout::{Alignment, Rect},
    text::{Line, Span, Text},
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
};

use super::view_model::{CommandGuideVm, Look};
use crate::settings::{HighlightGroup, Theme};

/// The most `vm` can scroll in `inner_height` rows.
pub fn max_scroll(vm: &CommandGuideVm, inner_height: u16) -> u16 {
    vm.lines
        .len()
        .saturating_sub(usize::from(inner_height))
        .min(usize::from(u16::MAX)) as u16
}

/// Draws `vm` over 80% of `area`, from its line `scroll` (clamped); the rows inside.
pub fn draw(
    frame: &mut Frame<'_>,
    area: Rect,
    theme: &Theme,
    vm: &CommandGuideVm,
    scroll: u16,
) -> u16 {
    // 80% of the screen, centered
    let popup_width = (area.width as f32 * 0.8) as u16;
    let popup_height = (area.height as f32 * 0.8) as u16;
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
        .style(theme.style(HighlightGroup::Normal));
    let inner_area = block.inner(popup_area);
    frame.render_widget(block, popup_area);
    let scroll = scroll.min(max_scroll(vm, inner_area.height));
    let text = Text::from(
        vm.lines
            .iter()
            .map(|line| match line.look {
                Look::Plain => Line::from(line.text.clone()),
                Look::Heading | Look::Code => Line::from(vec![Span::styled(
                    line.text.clone(),
                    theme.style(HighlightGroup::Normal),
                )]),
                Look::Note => Line::from(vec![Span::styled(
                    line.text.clone(),
                    theme.style(HighlightGroup::Timestamp),
                )]),
            })
            .collect::<Vec<_>>(),
    );
    let paragraph = Paragraph::new(text)
        .wrap(Wrap { trim: true })
        .scroll((scroll, 0))
        .style(theme.style(HighlightGroup::Normal));
    frame.render_widget(paragraph, inner_area);
    inner_area.height
}

#[cfg(test)]
mod tests;
