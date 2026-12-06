//! Draws the forward popup from its view model.

use ratatui::{
    Frame,
    layout::{Position, Rect},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph},
};
use unicode_width::UnicodeWidthStr;

use super::view_model::ForwardVm;
use crate::settings::{BorderSurface, HighlightGroup, Theme};

/// Widest the popup gets, borders included.
const MAX_WIDTH: u16 = 60;

/// Draws `vm` centered in `area`; the popup's bounds and the row of the first chat, for
/// the mouse.
pub fn draw(frame: &mut Frame<'_>, area: Rect, theme: &Theme, vm: &ForwardVm) -> (Rect, u16) {
    let width = MAX_WIDTH.min(area.width);
    // Input, option, a blank line, the chats, a blank line and the hint
    let height = (vm.rows as u16 + 7).min(area.height);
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
    let content = Rect::new(
        inner.x + 1,
        inner.y,
        inner.width.saturating_sub(2),
        inner.height,
    );
    let (shown_text, column) = vm
        .input
        .visible(usize::from(content.width).saturating_sub(vm.prompt.width()));
    let mut lines = vec![
        Line::from(vec![
            Span::styled(vm.prompt.clone(), theme.style(HighlightGroup::FieldLabel)),
            Span::raw(shown_text),
        ]),
        Line::from(Span::styled(
            vm.option.clone(),
            theme.style(HighlightGroup::Description),
        )),
        Line::from(""),
    ];
    if let Some(empty) = &vm.empty {
        lines.push(Line::styled(
            empty.clone(),
            theme.style(HighlightGroup::Placeholder),
        ));
    }
    for (row, chat) in vm.chats.iter().enumerate() {
        let style = if row == vm.selected {
            theme.style(HighlightGroup::SelectedRow)
        } else {
            theme.style(HighlightGroup::Normal)
        };
        lines.push(Line::styled(chat.clone(), style));
    }
    lines.push(Line::from(""));
    lines.push(Line::styled(
        vm.hint.clone(),
        theme.style(HighlightGroup::Hint),
    ));
    frame.render_widget(Paragraph::new(lines), content);
    if vm.focused {
        let x = content.x + (vm.prompt.width() + column) as u16;
        frame.set_cursor_position(Position::new(x.min(content.right()), content.y));
    }
    (popup, content.y + 3)
}

#[cfg(test)]
mod tests;
