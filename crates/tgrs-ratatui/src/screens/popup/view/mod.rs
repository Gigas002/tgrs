//! Draws the popup from its view model: what it says and the text box stay in place, the
//! list scrolls under them.

use ratatui::{
    Frame,
    layout::{Position, Rect},
    style::{Color, Style},
    text::{Line, Span},
};
use tgrs_ratatui_ui::{atoms::pane, molecules::popup_list};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use super::view_model::{Entry, PopupVm};
use crate::{
    settings::{HighlightGroup, Theme},
    ui::text_input::TextInput,
    widgets::message::truncate_display_width,
};

/// Widest the popup gets, borders included.
const MAX_WIDTH: u16 = 76;
/// Narrowest the popup gets.
const MIN_WIDTH: u16 = 32;
/// Narrowest a popup with a text box gets.
const INPUT_WIDTH: u16 = 56;
/// Before the text of the text box.
const PROMPT: &str = "› ";

/// Where the popup was drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawn {
    /// Its bounds.
    pub popup: Rect,
    /// The entry on each line inside the frame.
    pub entries: Vec<Option<usize>>,
}

/// Lines, each with the entry it belongs to.
type Lines = Vec<(Line<'static>, Option<usize>)>;

/// Draws `vm` centered in `area` with the entry `selected` highlighted.
pub fn draw(
    frame: &mut Frame<'_>,
    area: Rect,
    theme: &Theme,
    vm: &PopupVm,
    selected: usize,
    input: &TextInput,
) -> Drawn {
    // Borders and a column of padding on both sides
    let width = usize::from(MAX_WIDTH.min(area.width).saturating_sub(4));
    let mut fixed = fixed_lines(theme, vm, width);
    let input_line = vm.input.is_some().then(|| {
        fixed.push(Line::default());
        fixed.len() - 1
    });
    if let Some(hint) = vm.input.as_ref().map(|i| i.hint).filter(|h| !h.is_empty()) {
        fixed.push(Line::styled(hint, theme.style(HighlightGroup::Muted)));
    }
    if let Some(notice) = &vm.notice {
        fixed.extend(
            wrap(notice, width)
                .into_iter()
                .map(|line| Line::styled(line, theme.style(HighlightGroup::Placeholder))),
        );
    }

    let list = list_lines(theme, vm, selected, width);
    let room = usize::from(area.height.saturating_sub(2));
    // A list keeps at least three rows: what is above it gives way
    let above = fixed.len().min(room.saturating_sub(list.len().min(3)));
    let skipped = if input_line.is_some() {
        fixed.len() - above
    } else {
        0
    };
    let fixed: Vec<Line<'static>> = fixed.into_iter().skip(skipped).take(above).collect();
    let visible = room - above;
    let last = list
        .iter()
        .rposition(|(_, entry)| *entry == Some(selected))
        .unwrap_or(usize::MAX);
    let offset = popup_list::scroll_offset(last, list.len(), visible);

    let content_width = fixed
        .iter()
        .chain(list.iter().map(|(line, _)| line))
        .map(Line::width)
        .max()
        .unwrap_or(0) as u16;
    let least = if vm.input.is_some() {
        INPUT_WIDTH
    } else {
        MIN_WIDTH
    };
    let min_width = (content_width + 4).max(least);
    let mut entries = vec![None; fixed.len()];
    let mut lines = fixed;
    for (line, entry) in list.into_iter().skip(offset).take(visible) {
        lines.push(line);
        entries.push(entry);
    }

    let title = truncate_display_width(&vm.title, width.saturating_sub(4));
    let text_width = usize::from(min_width.min(area.width).saturating_sub(4));
    let cursor = input_line
        .and_then(|line| line.checked_sub(skipped))
        .map(|row| {
            let (shown, column) = input.visible(text_width.saturating_sub(PROMPT.width()));
            let text = match &vm.input {
                Some(placeholder) if input.text().is_empty() => Span::styled(
                    placeholder.placeholder,
                    theme.style(HighlightGroup::Placeholder),
                ),
                _ => Span::raw(shown),
            };
            lines[row] = Line::from(vec![
                Span::styled(PROMPT, theme.style(HighlightGroup::FieldLabel)),
                text,
            ]);
            (row, column)
        });
    let popup = popup_list::draw_lines(frame, area, theme, &title, lines, 0, min_width);
    if let Some((row, column)) = cursor {
        let x = popup.x + 2 + (PROMPT.width() + column) as u16;
        let last_column = popup.right().saturating_sub(2);
        frame.set_cursor_position(Position::new(x.min(last_column), popup.y + 1 + row as u16));
    }
    Drawn { popup, entries }
}

/// What the popup says above its text box and its list.
fn fixed_lines(theme: &Theme, vm: &PopupVm, width: usize) -> Vec<Line<'static>> {
    let muted = theme.style(HighlightGroup::Muted);
    let mut lines: Vec<Line<'static>> = Vec::new();
    if !vm.subtitle.is_empty() {
        lines.extend(
            wrap(&vm.subtitle, width)
                .into_iter()
                .map(|line| Line::styled(line, muted)),
        );
    }
    let label_width = vm.fields.iter().map(|(label, _)| label.width()).max();
    for (label, value) in &vm.fields {
        let label_width = label_width.unwrap_or(0);
        let value_width = width.saturating_sub(label_width + 2).max(8);
        for (index, part) in wrap(value, value_width).into_iter().enumerate() {
            let label = if index == 0 { label.as_str() } else { "" };
            let padding = " ".repeat(label_width - label.width());
            lines.push(Line::from(vec![
                Span::styled(
                    format!("{padding}{label}  "),
                    theme.style(HighlightGroup::FieldLabel),
                ),
                Span::raw(part),
            ]));
        }
    }
    // Black on white in every theme, as scanners expect it
    let scannable = Style::new().fg(Color::Black).bg(Color::White);
    let code = vm.code.iter().cloned();
    lines.extend(code.map(|line| Line::from(Span::styled(line, scannable))));
    for line in &vm.lines {
        lines.extend(wrap(line, width).into_iter().map(Line::from));
    }
    lines.extend(tab_lines(theme, vm, width));
    lines
}

/// The tabs side by side, on as many lines as they take.
fn tab_lines(theme: &Theme, vm: &PopupVm, width: usize) -> Vec<Line<'static>> {
    let mut lines: Vec<Line<'static>> = Vec::new();
    for tab in &vm.tabs {
        let group = if tab.active {
            HighlightGroup::ActiveTab
        } else {
            HighlightGroup::Muted
        };
        let span = Span::styled(format!(" {} ", tab.label), theme.style(group));
        match lines.last_mut() {
            Some(line) if line.width() + span.width() <= width => line.push_span(span),
            _ => lines.push(Line::from(span)),
        }
    }
    lines
}

/// The entries, each on one line when its details fit on it.
fn list_lines(theme: &Theme, vm: &PopupVm, selected: usize, width: usize) -> Lines {
    let key = |entry: &Entry| entry.keys.first().map(ToString::to_string);
    let key_width = vm
        .entries
        .iter()
        .filter_map(key)
        .map(|key| key.width())
        .max()
        .unwrap_or(0);
    let mut lines = Lines::new();
    for (index, entry) in vm.entries.iter().enumerate() {
        if !entry.heading.is_empty() {
            let heading = Line::styled(
                entry.heading.clone(),
                theme.style(HighlightGroup::FieldLabel),
            );
            lines.push((heading, None));
        }
        let is_selected = index == selected;
        let mut spans = vec![pane::selection_marker(theme, is_selected)];
        if key_width > 0 {
            let key = key(entry).unwrap_or_default();
            let padding = " ".repeat(key_width - key.width());
            spans.push(Span::styled(
                format!("{padding}{key} "),
                theme.style(HighlightGroup::Shortcut),
            ));
        }
        if let Some(icon) = entry.icon {
            spans.push(Span::raw(format!("{} ", icon.glyph())));
        }
        let group = if entry.danger {
            HighlightGroup::Error
        } else if entry.active {
            HighlightGroup::Strong
        } else if entry.action.is_none() {
            HighlightGroup::Disabled
        } else {
            HighlightGroup::Normal
        };
        let before: usize = spans.iter().map(Span::width).sum();
        let label = truncate_display_width(&entry.label, width.saturating_sub(before));
        let mark = if entry.active { " ✓" } else { "" };
        spans.push(Span::styled(format!("{label}{mark}"), theme.style(group)));
        let used: usize = spans.iter().map(Span::width).sum();
        let detail = Span::styled(
            truncate_display_width(&entry.detail, width.saturating_sub(before)),
            theme.style(HighlightGroup::Muted),
        );
        let indent = Span::raw(" ".repeat(before));
        let mut own = Vec::new();
        if entry.detail.is_empty() {
            own.push(Line::from(spans));
        } else if used + 2 + detail.width() <= width {
            spans.extend([Span::raw("  "), detail]);
            own.push(Line::from(spans));
        } else {
            own.push(Line::from(spans));
            own.push(Line::from(vec![indent.clone(), detail]));
        }
        if is_selected && !entry.sides.is_empty() {
            own.push(sides_line(theme, entry, indent));
        }
        for line in own {
            let line = if is_selected {
                line.style(theme.style(HighlightGroup::SelectedRow))
            } else {
                line
            };
            lines.push((line, Some(index)));
        }
    }
    lines
}

/// What else the highlighted entry offers, with its keys.
fn sides_line(theme: &Theme, entry: &Entry, indent: Span<'static>) -> Line<'static> {
    let mut spans = vec![indent];
    for (index, side) in entry.sides.iter().enumerate() {
        if index > 0 {
            spans.push(Span::raw("  "));
        }
        if let Some(key) = entry.side_keys.get(index).filter(|key| !key.is_empty()) {
            spans.push(Span::styled(
                format!("{key} "),
                theme.style(HighlightGroup::Shortcut),
            ));
        }
        let mark = if side.active { " ✓" } else { "" };
        spans.push(Span::raw(format!("{}{mark}", side.label)));
    }
    Line::from(spans)
}

/// Splits `text` into lines at most `width` wide, at spaces where it can and at its own
/// line breaks.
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

#[cfg(test)]
mod tests;
