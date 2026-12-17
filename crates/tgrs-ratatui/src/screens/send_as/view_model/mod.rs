//! What the send-as popup shows, from its state: the popup list's title, rows and selection.

use super::{CHOICES, SendAsPopup};
use crate::{app::action::Action, ui::component_name::ComponentName};
use ratatui::text::Span;
use tgrs_ratatui_ui::molecules::popup_list::{PopupRow, Props};
use tgrs_tdlib::client::SendAs;

/// What `popup` shows: None while it's closed.
pub fn build(popup: &SendAsPopup) -> Option<Props> {
    if !popup.visible {
        return None;
    }
    let rows: Vec<PopupRow> = CHOICES
        .iter()
        .map(|(send_as, label)| PopupRow {
            key: key_label(popup, *send_as),
            label: vec![Span::raw(*label)],
            disabled: false,
        })
        .collect();
    Some(Props {
        title: title(popup),
        rows,
        selected: popup.selected,
        min_width: 32,
    })
}

/// The popup's title, e.g. `Send 2 images as` or, with other files,
/// `Send 2 images (and 1 other file) as`.
pub(super) fn title(popup: &SendAsPopup) -> String {
    let plural = |n: usize, one: &str, many: &str| {
        if n == 1 {
            format!("{n} {one}")
        } else {
            format!("{n} {many}")
        }
    };
    let images = if popup.images == 1 && popup.others == 0 {
        "the image".to_owned()
    } else {
        plural(popup.images, "image", "images")
    };
    match popup.others {
        0 => format!("Send {images} as"),
        n => format!(
            "Send {images} (and {}) as",
            plural(n, "other file", "other files")
        ),
    }
}

/// The shortest key of the popup bound to sending `send_as`, e.g. `p`.
pub(super) fn key_label(popup: &SendAsPopup, send_as: SendAs) -> String {
    popup
        .app_context
        .keymap_config()
        .get_key_of_single_action(ComponentName::SendAs, Action::SendAsChosen(send_as))
        .iter()
        .map(ToString::to_string)
        .min_by_key(|key| (key.chars().count(), key.clone()))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
