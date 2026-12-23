//! Draws the composer from its view model: the frame with its title and count, the text
//! with its selection, and the cursor.

use ratatui::{
    Frame,
    layout::{Position, Rect},
    text::{Line, Span},
    widgets::{Clear, Paragraph},
};
use tgrs_ratatui_ui::{atoms::pane, molecules::popup_list};

use super::view_model::{Body, InlineVm, PromptVm};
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

/// Most answers of an inline bot shown at once.
const INLINE_ROWS: usize = 8;

/// Draws the answers of an inline bot right over the composer at `area`.
pub fn draw_inline(frame: &mut Frame<'_>, area: Rect, theme: &Theme, vm: &InlineVm) {
    let rows = popup_list::lines(theme, &vm.rows, vm.selected);
    let height = (rows.len().min(INLINE_ROWS) as u16 + 2).min(area.y);
    if height < 3 {
        return;
    }
    let visible = usize::from(height - 2);
    let offset = popup_list::scroll_offset(vm.selected, rows.len(), visible);
    let panel = Rect::new(area.x, area.y - height, area.width, height);
    let shown: Vec<Line> = rows.into_iter().skip(offset).take(visible).collect();
    let block = pane::composer_block(theme, pane::title(&vm.title), true);
    frame.render_widget(Clear, panel);
    frame.render_widget(Paragraph::new(shown).block(block), panel);
}

#[cfg(test)]
mod tests;
