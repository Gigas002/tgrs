//! Draws the profile editor from its view model.

use ratatui::{
    Frame,
    layout::{Position, Rect},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph},
};
use unicode_width::UnicodeWidthStr;

use super::view_model::{EditProfileVm, Note};
use crate::settings::{BorderSurface, HighlightGroup, Theme};

/// Widest the popup gets, borders included.
const MAX_WIDTH: u16 = 64;

/// Draws `vm` centered in `area`, the labels right-aligned; the popup's bounds.
pub fn draw(frame: &mut Frame<'_>, area: Rect, theme: &Theme, vm: &EditProfileVm) -> Rect {
    let width = MAX_WIDTH.min(area.width);
    // A row per field and the status, inside the borders
    let height = (vm.fields.len() as u16 + 4).min(area.height);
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
            format!(" {} ", vm.title),
            theme.style(HighlightGroup::ModalTitle),
        ))
        .style(theme.style(HighlightGroup::Normal));
    let inner = block.inner(popup);
    frame.render_widget(block, popup);
    // A column of padding on both sides, like the other modals
    let content = Rect::new(
        inner.x + 1,
        inner.y,
        inner.width.saturating_sub(2),
        inner.height,
    );
    let label_width = vm
        .fields
        .iter()
        .map(|field| field.label.width())
        .max()
        .unwrap_or(0);
    // The label, two spaces, and `@` before the username
    let prefix_width = label_width + 2;
    let input_width = usize::from(content.width).saturating_sub(prefix_width + 1);
    let mut lines = Vec::new();
    let mut cursor = None;
    for (row, field) in vm.fields.iter().enumerate() {
        let label_style = theme.style(if field.active {
            HighlightGroup::ActiveField
        } else {
            HighlightGroup::FieldLabel
        });
        let (shown, column) = field.input.visible(input_width);
        lines.push(Line::from(vec![
            Span::styled(format!("{:>label_width$}  ", field.label), label_style),
            Span::styled(field.prefix.clone(), theme.style(HighlightGroup::Muted)),
            Span::raw(shown),
        ]));
        if field.active {
            cursor = Some((row as u16, prefix_width + 1 + column));
        }
    }
    let status = match &vm.status {
        Note::Hint(text) => Span::styled(text.clone(), theme.style(HighlightGroup::Hint)),
        Note::Progress(text) => Span::styled(text.clone(), theme.style(HighlightGroup::Loading)),
        Note::Error(text) => Span::styled(text.clone(), theme.style(HighlightGroup::Warning)),
    };
    lines.push(Line::from(""));
    lines.push(Line::from(status));
    frame.render_widget(Paragraph::new(lines), content);
    if vm.cursor
        && let Some((row, column)) = cursor
    {
        let x = (content.x + column as u16).min(content.right());
        frame.set_cursor_position(Position::new(x, content.y + row));
    }
    popup
}

#[cfg(test)]
mod tests;
