//! Draws the reply line from its view model.

use ratatui::{
    Frame,
    layout::Rect,
    text::{Line, Span, Text},
    widgets::{Paragraph, Wrap},
};
use tgrs_app::assets::Icon;
use tgrs_ratatui_ui::atoms::pane;

use super::view_model::ReplyMessageVm;
use crate::settings::{HighlightGroup, Theme};

/// Draws `vm` framed in `area`: `↪` in the reply target's color, like the message it
/// marks, then the text, wrapped.
pub fn draw(frame: &mut Frame<'_>, area: Rect, theme: &Theme, vm: &ReplyMessageVm) {
    let text = Text::from(Line::from(vec![
        Span::styled(
            format!("{} ", Icon::Forward.glyph()),
            theme.style(HighlightGroup::ReplyTargetBorder),
        ),
        Span::styled(vm.text.clone(), theme.style(HighlightGroup::ChatPreview)),
    ]));
    let block = pane::block(theme, pane::title(&vm.title), false);
    frame.render_widget(
        Paragraph::new(text).block(block).wrap(Wrap { trim: true }),
        area,
    );
}

#[cfg(test)]
mod tests;
