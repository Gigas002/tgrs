//! Draws the profile popup from its view model: the labels in a column, the values
//! wrapped after them, scrolled.

use ratatui::{
    Frame,
    layout::Rect,
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph},
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use super::view_model::ProfileVm;
use crate::settings::{BorderSurface, HighlightGroup, Theme};

/// Widest the popup gets, borders included.
const MAX_WIDTH: u16 = 64;

/// Draws `vm` centered in `area` from its line `scroll` (clamped); the popup's bounds and
/// the most it can scroll.
pub fn draw(
    frame: &mut Frame<'_>,
    area: Rect,
    theme: &Theme,
    vm: &ProfileVm,
    scroll: usize,
) -> (Rect, usize) {
    let width = MAX_WIDTH.max(vm.title.width() as u16 + 6).min(area.width);
    // Borders and a column of padding on both sides
    let lines = lines(theme, vm, usize::from(width.saturating_sub(4)));
    let height = (lines.len() as u16 + 2).min(area.height);
    let popup = Rect::new(
        area.x + area.width.saturating_sub(width) / 2,
        area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    );
    let visible = usize::from(height.saturating_sub(2));
    let max_scroll = lines.len().saturating_sub(visible);
    let scroll = scroll.min(max_scroll);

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
    let content = Rect::new(
        inner.x + 1,
        inner.y,
        inner.width.saturating_sub(2),
        inner.height,
    );
    let shown: Vec<Line<'static>> = lines.into_iter().skip(scroll).collect();
    frame.render_widget(Paragraph::new(shown), content);
    (popup, max_scroll)
}

/// Splits `text` into lines at most `width` wide, at spaces where it can and
/// at its own line breaks.
pub fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split(' ') {
            let sep = usize::from(!line.is_empty());
            if line.width() + sep + word.width() <= width {
                if sep == 1 {
                    line.push(' ');
                }
                line.push_str(word);
                continue;
            }
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            // A word wider than a line is cut
            for c in word.chars() {
                if line.width() + c.width().unwrap_or(0) > width {
                    lines.push(std::mem::take(&mut line));
                }
                line.push(c);
            }
        }
        lines.push(line);
    }
    lines
}

/// The rows of `vm`, labels in a column before values wrapped to `width`.
pub fn lines(theme: &Theme, vm: &ProfileVm, width: usize) -> Vec<Line<'static>> {
    let fields = &vm.fields;
    let label_width = fields
        .iter()
        .map(|(label, _)| label.width())
        .max()
        .unwrap_or(0);
    let value_width = width.saturating_sub(label_width + 2).max(8);
    let mut lines = Vec::new();
    for (label, value) in fields {
        for (index, part) in wrap(value, value_width).into_iter().enumerate() {
            let label = if index == 0 { label.as_str() } else { "" };
            lines.push(Line::from(vec![
                Span::styled(
                    format!("{label:>label_width$}  "),
                    theme.style(HighlightGroup::FieldLabel),
                ),
                Span::raw(part),
            ]));
        }
    }
    if let Some(loading) = &vm.loading {
        lines.push(Line::styled(
            loading.clone(),
            theme.style(HighlightGroup::Loading),
        ));
    }
    lines
}

#[cfg(test)]
mod tests;
