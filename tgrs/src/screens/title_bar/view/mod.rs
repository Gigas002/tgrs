//! Draws the title bar from its view model.

use ratatui::{
    Frame,
    layout::Rect,
    text::{Line, Span},
    widgets::Paragraph,
};

use super::view_model::{Status, TitleBarVm};
use crate::settings::{HighlightGroup, Theme};

/// Draws `vm` on the line `area`.
pub fn draw(frame: &mut Frame<'_>, area: Rect, theme: &Theme, vm: &TitleBarVm) {
    let mut spans = vec![Span::styled(
        format!(" {} ", vm.title),
        theme.style(HighlightGroup::HeaderTitle),
    )];
    match &vm.status {
        Status::Connected { label, name } => {
            spans.push(Span::styled(
                format!(" {label} "),
                theme.style(HighlightGroup::HeaderLabel),
            ));
            spans.push(Span::styled(
                format!("{name} "),
                theme.style(HighlightGroup::Strong),
            ));
        }
        Status::Loading(text) => spans.push(Span::styled(
            format!(" {text} "),
            theme.style(HighlightGroup::HeaderWarning),
        )),
    }
    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(theme.style(HighlightGroup::Normal)),
        area,
    );
}

#[cfg(test)]
mod tests;
