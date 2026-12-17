//! What the notification settings popup shows, from its state: the popup list's title, rows and selection.

use super::{LABEL_WIDTH, NotificationSettingsPopup, Row, TITLE};
use crate::settings::HighlightGroup;
use ratatui::text::Span;
use tgrs_core::model::{NotificationOption, NotificationTarget};
use tgrs_ratatui_ui::{
    molecules::popup_list::{PopupRow, Props},
    tokens::theme::Theme,
};

fn on_off(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

/// What `popup` shows, with `theme`'s styles; None while it's closed.
pub fn build(popup: &NotificationSettingsPopup, theme: &Theme) -> Option<Props> {
    if !popup.visible {
        return None;
    }
    let rows: Vec<PopupRow> = if popup.settings.is_none() {
        vec![PopupRow {
            key: String::new(),
            label: vec![Span::raw("Loading…")],
            disabled: true,
        }]
    } else {
        popup
            .rows
            .iter()
            .map(|row| match row {
                Row::Header(scope) => PopupRow {
                    key: String::new(),
                    label: vec![Span::styled(
                        header_text(popup, *scope),
                        theme.style(HighlightGroup::ModalTitle),
                    )],
                    disabled: false,
                },
                Row::Option(target, option) => PopupRow {
                    key: String::new(),
                    label: vec![
                        Span::raw(format!("  {:LABEL_WIDTH$}", option.label())),
                        Span::raw(value_text(popup, *target, *option)),
                    ],
                    disabled: false,
                },
            })
            .collect()
    };
    let selected = if popup.is_option(popup.selected) {
        popup.selected
    } else {
        usize::MAX
    };
    Some(Props {
        title: TITLE.to_owned(),
        rows,
        selected,
        min_width: 56,
    })
}

pub(super) fn header_text(
    popup: &NotificationSettingsPopup,
    scope: Option<tgrs_core::model::NotificationScope>,
) -> String {
    match scope {
        Some(scope) => scope.label().to_owned(),
        None => match popup.settings.as_ref().and_then(|s| s.chat.as_ref()) {
            Some(chat) if !chat.title.is_empty() => format!("This chat · {}", chat.title),
            _ => "This chat".to_owned(),
        },
    }
}

/// The value shown for an option, e.g. `on` or `default (off)`.
pub(super) fn value_text(
    popup: &NotificationSettingsPopup,
    target: NotificationTarget,
    option: NotificationOption,
) -> String {
    let Some(settings) = popup.settings.as_ref() else {
        return String::new();
    };
    match target {
        NotificationTarget::Scope(scope) => settings
            .scope(scope)
            .map_or("?", |scope| on_off(scope.get(option)))
            .to_owned(),
        NotificationTarget::Chat(_) => {
            let Some(chat) = settings.chat.as_ref() else {
                return String::new();
            };
            match chat.get(option) {
                Some(on) => on_off(on).to_owned(),
                None => format!("default ({})", on_off(settings.effective(chat, option))),
            }
        }
    }
}

#[cfg(test)]
mod tests;
