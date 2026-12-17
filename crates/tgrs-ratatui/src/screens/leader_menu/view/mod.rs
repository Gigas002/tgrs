//! Draws the leader menu from its view model: one column, or two side by side when the
//! entries don't fit the height and two columns fit the width.

use ratatui::{
    Frame,
    layout::Rect,
    text::{Line, Span},
};
use tgrs_ratatui_ui::molecules::popup_list::{self, Props};

use super::Layout;
use crate::settings::Theme;

/// Draws `vm` centered in `area`; where it went, for the mouse.
pub(super) fn draw(frame: &mut Frame<'_>, area: Rect, theme: &Theme, vm: &Props) -> Layout {
    let mut lines = popup_list::lines(theme, &vm.rows, vm.selected);
    let visible = usize::from(area.height.saturating_sub(2));
    // Too many for the height: side by side in two columns, when they fit
    let half = lines.len().div_ceil(2);
    let left_width = lines[..half].iter().map(Line::width).max().unwrap_or(0);
    let right_width = lines[half..].iter().map(Line::width).max().unwrap_or(0);
    let two_columns_fit = left_width + 2 + right_width + 4 <= usize::from(area.width);
    let mut columns = None;
    let selected_line = if lines.len() > visible && two_columns_fit {
        // The highlight is on the entry, not on the whole line
        for line in &mut lines {
            let style = std::mem::take(&mut line.style);
            for span in &mut line.spans {
                span.style = style.patch(span.style);
            }
            // Pad the left entries so the right column lines up
            if line.width() < left_width {
                line.spans
                    .push(Span::styled(" ".repeat(left_width - line.width()), style));
            }
        }
        let right = lines.split_off(half);
        for (line, right) in lines.iter_mut().zip(right) {
            line.spans.push(Span::raw("  "));
            line.spans.extend(right.spans);
        }
        columns = Some(half);
        vm.selected % half
    } else {
        vm.selected
    };
    let offset = popup_list::scroll_offset(selected_line, lines.len(), visible);
    let popup = popup_list::draw_lines(frame, area, theme, &vm.title, lines, offset, vm.min_width);
    // A border and a column of padding before the entries
    let right_x = popup.x + 2 + left_width as u16 + 2;
    Layout {
        popup,
        offset,
        columns: columns.map(|half| (half, right_x)),
    }
}

#[cfg(test)]
mod tests;
