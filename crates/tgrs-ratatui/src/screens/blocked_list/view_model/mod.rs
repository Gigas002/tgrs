//! What the blocked list popup shows, from its state: the popup list's title, rows and selection.

use super::BlockedList;
use crate::{app::action::Action, ui::component_name::ComponentName};
use ratatui::text::Span;
use tgrs_core::model::{ChatKind, TdMessageSender};
use tgrs_ratatui_ui::molecules::popup_list::{PopupRow, Props};

/// What `list` shows: None while it's closed.
pub fn build(list: &BlockedList) -> Option<Props> {
    if !list.visible {
        return None;
    }
    let placeholder = |text: &'static str| PopupRow {
        key: String::new(),
        label: vec![Span::raw(text)],
        disabled: true,
    };
    let rows: Vec<PopupRow> = match list.entries.as_ref() {
        None => vec![placeholder("Loading…")],
        Some(entries) if entries.is_empty() => vec![placeholder("No one is blocked")],
        Some(entries) => entries
            .iter()
            .map(|entry| {
                let icon = match entry.sender {
                    TdMessageSender::User(_) => ChatKind::Private.icon(),
                    TdMessageSender::Chat(_) => ChatKind::Channel.icon(),
                };
                PopupRow {
                    key: String::new(),
                    label: vec![Span::raw(format!("{icon} {}", entry.name))],
                    disabled: false,
                }
            })
            .collect(),
    };
    let selected = if list.len() > 0 {
        list.selected
    } else {
        usize::MAX
    };
    Some(Props {
        title: title(list),
        rows,
        selected,
        min_width: 36,
    })
}

fn title(list: &BlockedList) -> String {
    let count = match list.entries.as_ref() {
        Some(entries) if !entries.is_empty() => format!(" ({})", entries.len()),
        _ => String::new(),
    };
    match unblock_key(list) {
        Some(key) if list.len() > 0 => format!("Blocked{count} · {key} unblocks"),
        _ => format!("Blocked{count}"),
    }
}

/// The key that unblocks, for the title.
fn unblock_key(list: &BlockedList) -> Option<String> {
    let mut keys = list
        .app_context
        .keymap_config()
        .get_key_of_single_action(ComponentName::BlockedList, Action::BlockedListUnblock);
    keys.sort_by_key(|key| key.to_string().len());
    keys.first().map(ToString::to_string)
}

#[cfg(test)]
mod tests;
