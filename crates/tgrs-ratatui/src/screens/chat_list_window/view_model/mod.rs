//! What the chat list shows, from its state: the search bar while searching, and a row
//! for each chat the list can reach.

use super::ChatListWindow;
use crate::widgets::list_row::{self, PaneProps};
use tgrs_i18n::t;
use unicode_width::UnicodeWidthStr;

/// The chat list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatListVm {
    /// The search bar, while searching.
    pub search: Option<SearchVm>,
    /// The chats.
    pub list: PaneProps,
}

/// The search bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchVm {
    /// The frame's title.
    pub title: String,
    /// What was typed, then the cursor's mark.
    pub text: String,
    /// Where the cursor goes: the width of what was typed, in columns.
    pub cursor: usize,
}

/// What `list` shows: its first `reach` chats, the ones it can scroll to.
pub fn build(list: &ChatListWindow, reach: usize) -> ChatListVm {
    let store = list.app_context.store();
    let today = list.app_context.today();
    ChatListVm {
        search: list.search_mode.then(|| SearchVm {
            title: t!("tui-chat-list-search-chats").to_owned(),
            text: format!("{}_", list.search_input),
            cursor: list.search_input.width(),
        }),
        list: PaneProps {
            title: match list.app_context.session().sidebar.folder {
                tgrs_core::model::ChatFolderFilter::All => t!("tui-chat-list-chats").to_owned(),
                folder => t!("tui-chat-list-chats-folder", folder = folder.label()),
            },
            focused: list.focused,
            empty: None,
            rows: list
                .visible_chats
                .iter()
                .take(reach)
                .map(|chat| list_row::chat_props(chat, store, today))
                .collect(),
        },
    }
}

#[cfg(test)]
mod tests;
