//! Draws the composer from its view model: the frame with its title and count, the text
//! with its selection, and the cursor.

use ratatui::{
    Frame,
    layout::{Position, Rect},
    text::{Line, Span},
    widgets::Paragraph,
};
use tgrs_ratatui_ui::atoms::pane;

use super::view_model::{Body, PromptVm};
use crate::settings::{HighlightGroup, Theme};

/// Draws `vm` in `area`.
pub fn draw(frame: &mut Frame<'_>, area: Rect, theme: &Theme, vm: &PromptVm) {
    let (text, style_text, cursor) = match &vm.body {
        Body::Text { rows, cursor } => {
            let normal = theme.style(HighlightGroup::MessageBody);
            let selected = theme.style(HighlightGroup::SelectedRow);
            let lines = rows
                .iter()
                .map(|runs| {
                    Line::from(
                        runs.iter()
                            .map(|(text, is_selected)| {
                                Span::styled(
                                    text.clone(),
                                    if *is_selected { selected } else { normal },
                                )
                            })
                            .collect::<Vec<_>>(),
                    )
                })
                .collect::<Vec<Line>>();
            (lines, theme.style(HighlightGroup::Normal), Some(*cursor))
        }
        Body::Placeholder(text) => (
            vec![Line::from(text.clone())],
            theme.style(HighlightGroup::Placeholder),
            None,
        ),
    };
    let mut block = pane::composer_block(theme, pane::title(&vm.title), cursor.is_some());
    if let Some(counter) = &vm.counter {
        let style = if counter.over {
            theme.style(HighlightGroup::Error)
        } else {
            theme.style(HighlightGroup::MessageSecondary)
        };
        block = block.title(Line::from(Span::styled(counter.text.clone(), style)).right_aligned());
    }
    frame.render_widget(Paragraph::new(text).style(style_text).block(block), area);
    if let Some((column, row)) = cursor {
        frame.set_cursor_position(Position {
            x: area.x + column + 1,
            y: area.y + row + 1,
        });
    }
}

#[cfg(test)]
mod tests;
