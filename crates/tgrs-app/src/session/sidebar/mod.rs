//! The chat list: the folder tab, the search filter, the filtered chats and the forum
//! whose topics replace the list.

use nucleo_matcher::{Matcher, Utf32Str};
use tgrs_core::model::{ChatFolderFilter, ChatListEntry};

/// The chat list's state.
#[derive(Debug, Clone, Default)]
pub struct SidebarState {
    /// The search box's text.
    pub filter: String,
    /// The folder tab.
    pub folder: ChatFolderFilter,
    /// The chats to show, filtered.
    pub chats: Vec<ChatListEntry>,
    /// When set, the list shows this forum's topics instead of the chats.
    pub forum_chat_id: Option<i64>,
    /// Most-recently-opened chat ids (newest first) for `Ctrl+Tab` / `Ctrl+Shift+Tab`.
    pub mru_chats: Vec<i64>,
    /// Chats loaded in the folder's list, unfiltered.
    loaded: usize,
    /// More were asked for: of the archive or not, with this many loaded.
    asked: Option<(bool, usize)>,
    /// Bumped on every refresh, for views that memoize on it.
    pub revision: u64,
}

impl SidebarState {
    /// Replaces the chats with `all` (the folder's list from the store) filtered by the
    /// folder and the search text.
    pub fn refresh(&mut self, all: Vec<ChatListEntry>) {
        self.loaded = all.len();
        self.chats = filter_chats(all, self.folder, &self.filter);
        self.revision = self.revision.wrapping_add(1);
    }

    /// Whether more chats may come: none were asked for since the last ones came.
    pub fn has_more(&self) -> bool {
        self.loaded > 0 && self.asked != Some(self.page())
    }

    /// Remembers that more chats were asked for; false when they were already.
    pub fn ask_more(&mut self) -> bool {
        let more = self.has_more();
        self.asked = Some(self.page());
        more
    }

    fn page(&self) -> (bool, usize) {
        (self.folder == ChatFolderFilter::Archived, self.loaded)
    }

    /// The folder `delta` tabs away, wrapping around.
    pub fn stepped_folder(&self, delta: isize) -> ChatFolderFilter {
        let all = ChatFolderFilter::ALL;
        let cur = all.iter().position(|f| *f == self.folder).unwrap_or(0) as isize;
        all[(cur + delta).rem_euclid(all.len() as isize) as usize]
    }

    /// The chat `delta` rows from `open` (clamped), or the first chat when `open` isn't
    /// listed; `None` when that is `open` itself or the list is empty.
    pub fn stepped_chat(&self, open: i64, delta: isize) -> Option<i64> {
        if self.chats.is_empty() {
            return None;
        }
        let len = self.chats.len() as isize;
        let next = match self.chats.iter().position(|c| c.chat_id == open) {
            Some(cur) => (cur as isize + delta).clamp(0, len - 1) as usize,
            None => 0,
        };
        self.chats
            .get(next)
            .map(|c| c.chat_id)
            .filter(|&id| id != open)
    }

    /// Records `chat_id` as the most recently visited chat.
    pub fn record_open(&mut self, chat_id: i64) {
        if chat_id == 0 {
            return;
        }
        self.mru_chats.retain(|&id| id != chat_id);
        self.mru_chats.insert(0, chat_id);
        self.mru_chats.truncate(32);
    }

    /// Steps through MRU chat history (`forward = true` for `Ctrl+Tab`, `false` for `Ctrl+Shift+Tab`).
    pub fn stepped_mru(&self, open: i64, forward: bool) -> Option<i64> {
        if self.mru_chats.len() < 2 {
            return None;
        }
        let pos = self
            .mru_chats
            .iter()
            .position(|&id| id == open)
            .unwrap_or(0);
        let len = self.mru_chats.len();
        let next = if forward {
            (pos + 1) % len
        } else {
            (pos + len - 1) % len
        };
        self.mru_chats.get(next).copied().filter(|&id| id != open)
    }

    /// First (`last = false`) or last (`last = true`) chat in the current filtered list.
    pub fn edge_chat(&self, open: i64, last: bool) -> Option<i64> {
        let entry = if last {
            self.chats.last()
        } else {
            self.chats.first()
        }?;
        (entry.chat_id != open).then_some(entry.chat_id)
    }
}

/// The chats of `folder` whose name matches `filter` fuzzily (`rst` finds `Rust Talk`), the
/// best match first; all of them, in their order, while `filter` is blank.
pub fn filter_chats(
    all: Vec<ChatListEntry>,
    folder: ChatFolderFilter,
    filter: &str,
) -> Vec<ChatListEntry> {
    let chats = all
        .into_iter()
        .filter(|c| folder == ChatFolderFilter::Archived || folder.matches(c));
    let needle: Vec<char> = filter.trim().to_lowercase().chars().collect();
    if needle.is_empty() {
        return chats.collect();
    }
    let mut config = nucleo_matcher::Config::DEFAULT;
    config.prefer_prefix = true;
    let mut matcher = Matcher::new(config);
    let mut name = Vec::new();
    let mut scored: Vec<(u16, ChatListEntry)> = chats
        .filter_map(|chat| {
            name.clear();
            name.extend(chat.chat_name.chars());
            matcher
                .fuzzy_match(Utf32Str::Unicode(&name), Utf32Str::Unicode(&needle))
                .map(|score| (score, chat))
        })
        .collect();
    // Equal scores keep the chat list's order, the recent ones first
    scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    scored.into_iter().map(|(_, chat)| chat).collect()
}

#[cfg(test)]
mod tests;
