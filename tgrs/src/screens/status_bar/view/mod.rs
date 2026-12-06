//! Draws the status bar from its view model.

use ratatui::{
    Frame,
    layout::Rect,
    text::{Line, Span},
    widgets::Paragraph,
};

use super::view_model::StatusBarVm;
use crate::settings::{HighlightGroup, Theme};

/// Draws `vm` on the line `area`: the message, or the hints apart by dots.
pub fn draw(frame: &mut Frame<'_>, area: Rect, theme: &Theme, vm: &StatusBarVm) {
    let line = match vm {
        StatusBarVm::Message(message) => Line::from(Span::styled(
            format!(" {message}"),
            theme.style(HighlightGroup::Info),
        )),
        StatusBarVm::Hints(hints) => {
            let mut spans = vec![Span::raw(" ")];
            for (i, hint) in hints.iter().enumerate() {
                if i > 0 {
                    spans.push(Span::styled(" · ", theme.style(HighlightGroup::Decoration)));
                }
                spans.push(Span::styled(
                    hint.key.clone(),
                    theme.style(HighlightGroup::Shortcut),
                ));
                spans.push(Span::styled(
                    format!(" {}", hint.label),
                    theme.style(HighlightGroup::Hint),
                ));
            }
            Line::from(spans)
        }
    };
    frame.render_widget(
        Paragraph::new(line).style(theme.style(HighlightGroup::Normal)),
        area,
    );
}

#[cfg(test)]
mod tests;
