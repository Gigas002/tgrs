//! The chat list: the folder tab, the search filter, the filtered chats and the forum
//! whose topics replace the list.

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
}

/// The chats of `folder` whose name contains `filter` (ignoring ASCII case and the
/// surrounding blanks).
pub fn filter_chats(
    all: Vec<ChatListEntry>,
    folder: ChatFolderFilter,
    filter: &str,
) -> Vec<ChatListEntry> {
    let needle = filter.trim().to_ascii_lowercase();
    all.into_iter()
        .filter(|c| folder == ChatFolderFilter::Archived || folder.matches(c))
        .filter(|c| needle.is_empty() || c.chat_name.to_ascii_lowercase().contains(&needle))
        .collect()
}

#[cfg(test)]
mod tests;
