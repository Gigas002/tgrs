//! Draws the report popup from its view model.

use ratatui::{
    Frame,
    layout::Rect,
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
};
use tgrs_ratatui_ui::molecules::popup_list;

use super::view_model::{Note, ReportVm};
use crate::{
    settings::{BorderSurface, HighlightGroup, Theme},
    ui::text_input,
};

/// Widest a message popup gets, borders included.
const MESSAGE_WIDTH: u16 = 56;

/// Draws `vm` centered in `area`; the popup's bounds and its first visible row, for the
/// mouse.
pub fn draw(frame: &mut Frame<'_>, area: Rect, theme: &Theme, vm: &ReportVm) -> (Rect, usize) {
    match vm {
        ReportVm::Choose(props) => popup_list::render(frame, area, theme, props),
        ReportVm::Write {
            title,
            prompt,
            input,
            hint,
            focused,
        } => (
            text_input::draw_modal(
                frame,
                area,
                theme,
                title,
                prompt,
                input,
                Span::styled(hint.clone(), theme.style(HighlightGroup::Hint)),
                *focused,
            ),
            0,
        ),
        ReportVm::Message { title, note } => {
            let text = match note {
                Note::Progress(text) => {
                    Span::styled(text.clone(), theme.style(HighlightGroup::Loading))
                }
                Note::Error(text) => {
                    Span::styled(text.clone(), theme.style(HighlightGroup::Warning))
                }
            };
            (message(frame, area, theme, title, text), 0)
        }
    }
}

/// `text` wrapped in a popup titled `title`, centered in `area`; the popup's bounds.
fn message(
    frame: &mut Frame<'_>,
    area: Rect,
    theme: &Theme,
    title: &str,
    text: Span<'static>,
) -> Rect {
    let width = MESSAGE_WIDTH.min(area.width);
    let inner_width = usize::from(width.saturating_sub(4)).max(1);
    let rows = text.content.chars().count().div_ceil(inner_width).max(1) as u16;
    let height = (rows + 2).min(area.height);
    let popup = Rect::new(
        area.x + area.width.saturating_sub(width) / 2,
        area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    );
    frame.render_widget(Clear, popup);
    let block = Block::new()
        .borders(Borders::ALL)
        .border_type(theme.border_type(BorderSurface::Modal))
        .border_style(theme.style(HighlightGroup::ModalBorder))
        .title(Span::styled(
            format!(" {title} "),
            theme.style(HighlightGroup::ModalTitle),
        ))
        .style(theme.style(HighlightGroup::Normal));
    let inner = block.inner(popup);
    frame.render_widget(block, popup);
    let content = Rect::new(
        inner.x + 1,
        inner.y,
        inner.width.saturating_sub(2),
        inner.height,
    );
    frame.render_widget(
        Paragraph::new(Line::from(text)).wrap(Wrap { trim: true }),
        content,
    );
    popup
}

#[cfg(test)]
mod tests;
