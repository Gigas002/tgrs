//! Draws the chat pane from its view model: the frame, the pinned strip, and the messages
//! stacked up from the bottom.

use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListDirection, ListItem, ListState, Padding, Paragraph},
};
use tgrs_ratatui_ui::atoms::pane;

use super::view_model::{ChatVm, Title};
use crate::{
    settings::{HighlightGroup, Theme},
    ui::terminal::sanitize_terminal_line,
    widgets::message,
};

/// Where the pane's parts go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Areas {
    /// The pane, borders included.
    pub pane: Rect,
    /// Inside the borders, padded on top like the gap under the newest message.
    pub inner: Rect,
    /// The pinned strip: none high without pinned messages.
    pub pins: Rect,
    /// The messages.
    pub list: Rect,
}

/// Where the parts go in `area`, with or without the pinned strip.
pub fn areas(area: Rect, has_pins: bool) -> Areas {
    let inner = Block::new()
        .borders(Borders::ALL)
        .padding(Padding::top(1))
        .inner(area);
    let pin_h = if has_pins { 2u16 } else { 0u16 };
    let chat_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(pin_h), Constraint::Min(1)])
        .split(inner);
    Areas {
        pane: area,
        inner,
        pins: chat_layout[0],
        list: chat_layout[1],
    }
}

/// The title as a line: icon, name, topic, then what they're doing or their status.
fn title_line(title: &Title, theme: &Theme) -> Line<'static> {
    let (icon, name, topic, activity, status) = match title {
        Title::Plain(text) => return Line::from(pane::title(text)),
        Title::Chat {
            icon,
            name,
            topic,
            activity,
            status,
        } => (icon, name, topic, activity, status),
    };
    let marker = theme.style(HighlightGroup::ChatTypeMarker);
    let mut spans = vec![Span::raw(" ")];
    if let Some(icon) = icon {
        spans.push(Span::styled(format!("{icon} "), marker));
    }
    spans.push(Span::raw(sanitize_terminal_line(name)));
    if let Some((icon, name)) = topic {
        spans.push(Span::styled(format!(" › {icon} "), marker));
        spans.push(Span::raw(sanitize_terminal_line(name)));
    }
    if let Some(activity) = activity {
        spans.push(Span::styled(
            format!(" · {}", sanitize_terminal_line(activity)),
            theme.style(HighlightGroup::Shortcut),
        ));
    } else if let Some(status) = status {
        spans.push(Span::styled(
            format!(" · {}", sanitize_terminal_line(status)),
            theme.style(HighlightGroup::Description),
        ));
    }
    spans.push(Span::raw(" "));
    Line::from(spans)
}

/// Draws `vm` in `areas`, the list's selection in `state` counted from the newest item;
/// each item's height and the row of its preview, oldest first, or None when no chat is
/// open.
pub fn draw(
    frame: &mut Frame<'_>,
    areas: &Areas,
    theme: &Theme,
    vm: &ChatVm,
    state: &mut ListState,
) -> Option<Vec<(u16, Option<u16>)>> {
    let block =
        pane::block(theme, title_line(&vm.title, theme), vm.focused).padding(Padding::top(1));
    frame.render_widget(block, areas.pane);
    let inner = areas.inner;
    if let Some(empty) = &vm.empty {
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                empty.clone(),
                theme.style(HighlightGroup::Placeholder),
            )))
            .alignment(Alignment::Center),
            Rect::new(
                inner.x,
                inner.y + inner.height / 2,
                inner.width,
                1.min(inner.height),
            ),
        );
        return None;
    }
    let mut drawn = Vec::with_capacity(vm.messages.len() + 2);
    let mut items: Vec<ListItem<'_>> = Vec::with_capacity(vm.messages.len() + 2);
    for props in &vm.messages {
        let laid_out = message::render(props, theme, areas.list.width);
        let item = ListItem::new(laid_out.lines);
        drawn.push((item.height() as u16, laid_out.preview_row));
        items.push(item);
    }
    if let Some(sponsored) = &vm.sponsored {
        let mut lines = Vec::new();
        let mut header = vec![Span::styled(
            format!("  [{}] ", sanitize_terminal_line(&sponsored.badge)),
            theme.style(HighlightGroup::PinnedBadge),
        )];
        if !sponsored.title.is_empty() {
            header.push(Span::styled(
                sanitize_terminal_line(&sponsored.title),
                theme.style(HighlightGroup::Shortcut),
            ));
        }
        lines.push(Line::from(header));
        if !sponsored.body.is_empty() {
            lines.push(Line::from(Span::styled(
                format!("  {}", sanitize_terminal_line(&sponsored.body)),
                theme.style(HighlightGroup::ChatPreview),
            )));
        }
        if !sponsored.action.is_empty() || !sponsored.hint.is_empty() {
            let mut action_line = vec![Span::styled(
                format!("  {}", sanitize_terminal_line(&sponsored.action)),
                theme.style(HighlightGroup::MessageLink),
            )];
            if !sponsored.hint.is_empty() {
                action_line.push(Span::styled(
                    format!("  ({})", sanitize_terminal_line(&sponsored.hint)),
                    theme.style(HighlightGroup::Hint),
                ));
            }
            lines.push(Line::from(action_line));
        }
        let item = ListItem::new(lines);
        drawn.push((item.height() as u16, None));
        items.push(item);
    }
    if let Some(loading) = &vm.loading {
        let item = ListItem::new(Line::from(Span::styled(
            loading.clone(),
            theme.style(HighlightGroup::Loading),
        )));
        drawn.push((item.height() as u16, None));
        items.push(item);
    }
    // Drawn from the bottom up so the messages sit above the prompt when they don't fill
    // the pane: the list's first item is the newest
    items.reverse();
    // The selected message is framed by a card instead of a highlight
    let list = List::new(items)
        .repeat_highlight_symbol(true)
        .direction(ListDirection::BottomToTop);
    if let Some(pins) = &vm.pins {
        let pin_rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Length(1)])
            .split(areas.pins);
        let pin_title = Paragraph::new(Line::from(vec![
            Span::styled(pins.label.clone(), theme.style(HighlightGroup::PinnedBadge)),
            Span::styled(pins.hint.clone(), theme.style(HighlightGroup::Hint)),
        ]));
        let pin_line = Line::from(Span::styled(
            sanitize_terminal_line(&pins.preview),
            theme.style(HighlightGroup::ChatPreview),
        ));
        frame.render_widget(pin_title, pin_rows[0]);
        frame.render_widget(Paragraph::new(pin_line), pin_rows[1]);
    }
    frame.render_stateful_widget(list, areas.list, state);
    Some(drawn)
}

#[cfg(test)]
mod tests;
