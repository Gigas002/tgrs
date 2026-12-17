//! What the leader menu shows, from its state: an entry for each `[leader_menu]` key.

use ratatui::text::Span;
use tgrs_ratatui_ui::molecules::popup_list::{PopupRow, Props};

use super::LeaderMenu;

/// What `menu` shows: None while it's closed or has no entries.
pub fn build(menu: &LeaderMenu) -> Option<Props> {
    if !menu.visible {
        return None;
    }
    let rows: Vec<PopupRow> = menu
        .entries()
        .into_iter()
        .map(|entry| PopupRow {
            key: entry.key,
            label: vec![Span::raw(entry.description)],
            disabled: false,
        })
        .collect();
    (!rows.is_empty()).then(|| Props {
        title: "Space".to_owned(),
        rows,
        selected: menu.selected,
        min_width: 28,
    })
}

#[cfg(test)]
mod tests;
