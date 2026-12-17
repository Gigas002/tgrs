//! What the chat actions popup shows, from its state: the popup list's title, rows and selection.

use super::ChatActions;
use crate::{settings::HighlightGroup, widgets::message};
use ratatui::text::Span;
use tgrs_ratatui_ui::{
    molecules::popup_list::{PopupRow, Props},
    tokens::theme::Theme,
};

/// Widest the chat's name gets in the menu title.
const TITLE_NAME_WIDTH: usize = 30;

/// What `actions` shows, with `theme`'s styles; None while it's closed.
pub fn build(actions: &ChatActions, theme: &Theme) -> Option<Props> {
    if actions.chat.is_none() || actions.items.is_empty() {
        return None;
    }
    let rows: Vec<PopupRow> = actions
        .items
        .iter()
        .map(|item| {
            let mut label = vec![Span::raw(item.label)];
            if let Some(reason) = item.disabled {
                label.push(Span::styled(
                    format!(" ({reason})"),
                    theme.style(HighlightGroup::Muted),
                ));
            }
            if actions.armed == Some(item.command) {
                label.push(Span::styled(
                    "  again to confirm",
                    theme.style(HighlightGroup::Warning),
                ));
            }
            PopupRow {
                key: actions
                    .chat_list_keys(item.command)
                    .first()
                    .map(ToString::to_string)
                    .unwrap_or_default(),
                label,
                disabled: item.disabled.is_some(),
            }
        })
        .collect();
    Some(Props {
        title: title(actions),
        rows,
        selected: actions.selected,
        min_width: 28,
    })
}

fn title(actions: &ChatActions) -> String {
    match actions.chat.as_ref() {
        Some(chat) if !chat.title.is_empty() => {
            let name = message::truncate_display_width(&chat.title, TITLE_NAME_WIDTH);
            format!("{} {name}", chat.kind.icon())
        }
        _ => "Chat actions".to_owned(),
    }
}

#[cfg(test)]
mod tests;
