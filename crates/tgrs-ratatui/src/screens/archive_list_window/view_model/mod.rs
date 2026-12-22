//! What the archive pane shows, from its state: a row for each.

use super::ArchiveListWindow;
use crate::widgets::list_row::{self, PaneProps};
use tgrs_core::t;

/// What `list` shows.
pub fn build(list: &ArchiveListWindow) -> PaneProps {
    let store = list.app_context.store();
    let today = list.app_context.today();
    PaneProps {
        title: t!("tui-archive-list-archive").to_owned(),
        focused: list.focused,
        empty: Some(t!("tui-archive-list-no-archived-chats").to_owned()),
        rows: list
            .visible_chats
            .iter()
            .map(|chat| list_row::chat_props(chat, store, today))
            .collect(),
    }
}

#[cfg(test)]
mod tests;
