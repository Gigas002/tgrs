//! What the storage popup shows, from its state: the popup list's title, rows and selection.

use super::{Armed, Storage};
use crate::app::action::Action;
use ratatui::text::Span;
use tgrs_core::model::format_size;
use tgrs_ratatui_ui::molecules::popup_list::{PopupRow, Props};

/// What `storage` shows: None while it's closed.
pub fn build(storage: &Storage) -> Option<Props> {
    if !storage.visible {
        return None;
    }
    let info = |text: String| PopupRow {
        key: String::new(),
        label: vec![Span::raw(text)],
        disabled: true,
    };
    let rows: Vec<PopupRow> = match storage.usage.as_ref() {
        None => vec![info("Loading…".to_owned())],
        Some(usage) => std::iter::once(info(usage.summary()))
            .chain(usage.chats.iter().map(|chat| PopupRow {
                key: String::new(),
                label: vec![Span::raw(chat.summary())],
                disabled: false,
            }))
            .collect(),
    };
    let selected = if storage.chats().is_empty() {
        usize::MAX
    } else {
        storage.selected + 1
    };
    Some(Props {
        title: title(storage),
        rows,
        selected,
        min_width: 60,
    })
}

fn title(storage: &Storage) -> String {
    let again = |key: Option<String>, what: &str| match key {
        Some(key) => format!("Press {key} again to {what}"),
        None => format!("Press again to {what}"),
    };
    match storage.armed {
        Some(Armed::All) => again(
            storage.key_of(Action::StorageClearAll),
            "delete all cached files",
        ),
        Some(Armed::Chat(_)) => again(
            storage.key_of(Action::StorageClearChat),
            "delete this chat's files",
        ),
        None => {
            let mut title = match storage.usage.as_ref() {
                Some(usage) => format!("Storage · {}", format_size(usage.total())),
                None => "Storage".to_owned(),
            };
            if storage.usage.is_some() {
                if let Some(key) = storage.key_of(Action::StorageClearAll) {
                    title.push_str(&format!(" · {key} clear all"));
                }
                if !storage.chats().is_empty()
                    && let Some(key) = storage.key_of(Action::StorageClearChat)
                {
                    title.push_str(&format!(" · {key} clear chat"));
                }
            }
            title
        }
    }
}

#[cfg(test)]
mod tests;
