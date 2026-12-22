//! The chat list: the folder rail, the chat rows and a forum's topics.

use std::path::PathBuf;
use tgrs_core::t;

use tgrs_core::model::{
    ChatFolderFilter, ChatListEntry, TdMessageSender, format_short_timestamp, one_line,
};

use super::{ReadMark, initials};
use crate::{
    assets::Icon,
    session::{Overlay, Session},
};

/// Characters of the last message shown in a row.
const SNIPPET: usize = 32;

/// One folder tab of the rail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderVm {
    /// The folder.
    pub folder: ChatFolderFilter,
    /// Its name.
    pub label: &'static str,
    /// Its icon.
    pub icon: Icon,
    /// Chats in it with unread messages.
    pub unread: usize,
    /// It is the folder shown.
    pub active: bool,
}

/// One chat of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatRowVm {
    /// The chat.
    pub chat_id: i64,
    /// Its name.
    pub name: String,
    /// The initials for the avatar placeholder.
    pub initials: String,
    /// Seeds the avatar colour.
    pub avatar_seed: i64,
    /// The downloaded avatar.
    pub avatar: Option<PathBuf>,
    /// The person is online.
    pub online: bool,
    /// It is the open chat.
    pub selected: bool,
    /// When the last message came.
    pub time: String,
    /// The last outgoing message's read state.
    pub read: ReadMark,
    /// The draft, or the last message.
    pub snippet: String,
    /// `snippet` is a draft.
    pub has_draft: bool,
    /// Unread messages.
    pub unread: i32,
    /// Unread mentions.
    pub unread_mentions: i32,
    /// Muted.
    pub muted: bool,
    /// Pinned.
    pub pinned: bool,
}

/// One topic of a forum.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopicRowVm {
    /// The topic.
    pub topic_id: i32,
    /// Its name.
    pub name: String,
    /// When its last message came.
    pub time: String,
    /// Its last message.
    pub snippet: String,
    /// Unread messages.
    pub unread: i32,
    /// Muted.
    pub muted: bool,
    /// It is the topic shown.
    pub selected: bool,
}

/// A forum's topics, shown instead of the chats.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopicListVm {
    /// The forum.
    pub chat_id: i64,
    /// Its name.
    pub title: String,
    /// `N topics`, or that they are loading.
    pub subtitle: String,
    /// The whole forum is shown (no topic picked).
    pub all_selected: bool,
    /// The topics.
    pub topics: Vec<TopicRowVm>,
}

/// The chat list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatListVm {
    /// The folder rail.
    pub folders: Vec<FolderVm>,
    /// The main menu is open.
    pub menu_open: bool,
    /// The chats.
    pub chats: Vec<ChatRowVm>,
    /// A forum's topics instead of the chats.
    pub topics: Option<TopicListVm>,
}

/// The icon of a folder tab.
pub fn folder_icon(folder: ChatFolderFilter) -> Icon {
    match folder {
        ChatFolderFilter::All => Icon::FolderAll,
        ChatFolderFilter::Unread => Icon::FolderUnread,
        ChatFolderFilter::Personal => Icon::FolderPersonal,
        ChatFolderFilter::Groups => Icon::FolderGroups,
        ChatFolderFilter::Channels => Icon::FolderChannels,
        ChatFolderFilter::Archived => Icon::FolderArchive,
    }
}

impl Session {
    /// The chat list as drawn.
    pub fn chat_list_vm(&self) -> ChatListVm {
        let open = self.open_chat_id();
        let main = self.store.chat_list();
        let archived = self.store.archived_chat_list();
        let folders = ChatFolderFilter::ALL
            .into_iter()
            .map(|folder| {
                let list = if folder == ChatFolderFilter::Archived {
                    &archived
                } else {
                    &main
                };
                let unread = list
                    .iter()
                    .filter(|c| folder == ChatFolderFilter::Archived || folder.matches(c))
                    .filter(|c| c.unread_count > 0 || c.is_marked_as_unread)
                    .count();
                FolderVm {
                    folder,
                    label: folder.label(),
                    icon: folder_icon(folder),
                    unread,
                    active: self.sidebar.folder == folder,
                }
            })
            .collect();
        let me = self.store.me();
        let chats = self
            .sidebar
            .chats
            .iter()
            .map(|c| self.chat_row_vm(c, open, me))
            .collect();
        let topics = self
            .sidebar
            .forum_chat_id
            .filter(|&id| id == open && id != 0 && self.store.open_chat_is_forum())
            .map(|id| self.topic_list_vm(id));
        ChatListVm {
            folders,
            menu_open: matches!(self.overlay, Overlay::MainMenu),
            chats,
            topics,
        }
    }

    fn chat_row_vm(&self, c: &ChatListEntry, open: i64, me: i64) -> ChatRowVm {
        let draft = one_line(&self.store.draft(c.chat_id, None), SNIPPET);
        let (snippet, time, read) = c
            .last_message
            .as_ref()
            .map(|m| {
                let outgoing = matches!(m.sender(), TdMessageSender::User(uid) if uid == me);
                let read = if !outgoing {
                    ReadMark::None
                } else if c.last_read_outbox_message_id.is_some_and(|r| r >= m.id()) {
                    ReadMark::Read
                } else {
                    ReadMark::Sent
                };
                (
                    m.pinned_strip_preview(SNIPPET),
                    format_short_timestamp(m.timestamp()),
                    read,
                )
            })
            .unwrap_or((String::new(), String::new(), ReadMark::None));
        let has_draft = !draft.is_empty();
        ChatRowVm {
            chat_id: c.chat_id,
            name: c.chat_name.clone(),
            initials: initials(&c.chat_name),
            avatar_seed: c.chat_id,
            avatar: c
                .photo
                .as_ref()
                .and_then(|p| self.media.path(p.id).cloned()),
            online: c.is_online,
            selected: c.chat_id == open,
            time,
            read,
            snippet: if has_draft { draft } else { snippet },
            has_draft,
            unread: c.unread_count,
            unread_mentions: c.unread_mention_count,
            muted: c.is_muted,
            pinned: c.is_pinned,
        }
    }

    fn topic_list_vm(&self, chat_id: i64) -> TopicListVm {
        let open_topic = self.store.open_topic_id();
        let topics: Vec<TopicRowVm> = self
            .store
            .open_chat_topics_snapshot()
            .into_iter()
            .map(|t| {
                let (snippet, time) = t
                    .last_message
                    .as_ref()
                    .map(|m| {
                        (
                            m.pinned_strip_preview(SNIPPET),
                            format_short_timestamp(m.timestamp()),
                        )
                    })
                    .unwrap_or_default();
                TopicRowVm {
                    topic_id: t.topic_id,
                    selected: open_topic == Some(t.topic_id),
                    name: t.name,
                    time,
                    snippet,
                    unread: t.unread_count,
                    muted: t.is_muted,
                }
            })
            .collect();
        TopicListVm {
            chat_id,
            title: self
                .store
                .name_of_open_chat_id()
                .unwrap_or_else(|| t!("chat-list-forum", id = chat_id)),
            subtitle: if topics.is_empty() {
                t!("chat-list-loading-topics").to_owned()
            } else {
                t!("chat-list-topics", count = topics.len())
            },
            all_selected: open_topic.is_none(),
            topics,
        }
    }
}

#[cfg(test)]
mod tests;
