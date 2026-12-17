//! What the message actions popup shows, from its state: the popup list's title, rows and selection.

use super::MessageActions;
use crate::{app::action::MessageCommand, settings::HighlightGroup};
use ratatui::text::Span;
use tgrs_ratatui_ui::{
    molecules::popup_list::{PopupRow, Props},
    tokens::theme::Theme,
};

/// What `actions` shows, with `theme`'s styles; None while it's closed.
pub fn build(actions: &MessageActions, theme: &Theme) -> Option<Props> {
    if !actions.visible || actions.items.is_empty() {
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
            PopupRow {
                key: shortcut_label(actions, item.command),
                label,
                disabled: item.disabled.is_some(),
            }
        })
        .collect();
    Some(Props {
        title: "Message actions".to_owned(),
        rows,
        selected: actions.selected,
        min_width: 28,
    })
}

fn shortcut_label(actions: &MessageActions, command: MessageCommand) -> String {
    actions
        .chat_keys(command)
        .first()
        .map(ToString::to_string)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
