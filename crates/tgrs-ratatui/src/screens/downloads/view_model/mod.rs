//! What the downloads popup shows, from its state: the popup list's title, rows and selection.

use super::{Downloads, TITLE};
use ratatui::text::Span;
use tgrs_app::session::view_model::drawer::transfer_icon;
use tgrs_core::model::TransferState;
use tgrs_ratatui_ui::molecules::popup_list::{PopupRow, Props};

/// What `downloads` shows: None while it's closed.
pub fn build(downloads: &Downloads) -> Option<Props> {
    if !downloads.visible {
        return None;
    }
    let rows: Vec<PopupRow> = if downloads.entries.is_empty() {
        vec![PopupRow {
            key: String::new(),
            label: vec![Span::raw(
                "No downloads yet: s or x on a message starts one",
            )],
            disabled: true,
        }]
    } else {
        downloads
            .entries
            .iter()
            .map(|transfer| PopupRow {
                key: String::new(),
                label: vec![Span::raw(format!(
                    "{} {} · {}",
                    transfer_icon(&transfer.state).glyph(),
                    transfer.name,
                    transfer.status_text()
                ))],
                disabled: transfer.is_finished() && transfer.state != TransferState::Done,
            })
            .collect()
    };
    let selected = if downloads.entries.is_empty() {
        usize::MAX
    } else {
        downloads.selected
    };
    Some(Props {
        title: TITLE.to_owned(),
        rows,
        selected,
        min_width: 56,
    })
}

#[cfg(test)]
mod tests;
