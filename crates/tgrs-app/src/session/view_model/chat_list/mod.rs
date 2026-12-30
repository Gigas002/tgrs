//! The chat list: the folder rail, the chat rows and a forum's topics.

use std::{ops::Range, path::PathBuf};
use tgrs_i18n::t;

use tgrs_core::model::{
    ChatFolderFilter, ChatKind, ChatListEntry, MessageEntry, TdMessageSender, one_line,
};

use super::{ReadMark, color_seed, initials};
use tgrs_assets::Icon;

use crate::{
    session::Session,
    theme::chat_list::{Archive, ChatList, Media},
};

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
    /// All of those are muted.
    pub muted: bool,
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
    /// What kind of chat it is, if the theme wants to know and it is no person's.
    pub kind: Option<Icon>,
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
    /// What is before the last message in a color of its own: who wrote it, and what kind of
    /// media it has, as far as the theme wants to know.
    pub lead: String,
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

/// The archive, as a row over the chats.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveVm {
    /// What it is called.
    pub name: &'static str,
    /// The names of the last chats in it.
    pub chats: String,
    /// Where in `chats` those with unread messages are.
    pub unread_names: Vec<Range<usize>>,
    /// Chats in it with unread messages.
    pub unread: usize,
}

/// The chat list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatListVm {
    /// The folder rail.
    pub folders: Vec<FolderVm>,
    /// The archive over the chats, if the theme has it there.
    pub archive: Option<ArchiveVm>,
    /// What is shown instead of all chats, and left for them.
    pub inside: Option<&'static str>,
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

/// The icon of a kind of chat that isn't a person's.
fn kind_icon(kind: ChatKind) -> Option<Icon> {
    match kind {
        ChatKind::Group => Some(Icon::FolderGroups),
        ChatKind::Channel => Some(Icon::FolderChannels),
        ChatKind::Bot => Some(Icon::Bot),
        ChatKind::Secret => Some(Icon::Lock),
        ChatKind::Private | ChatKind::Saved | ChatKind::Archive => None,
    }
}

/// Whether `chat` counts as unread.
fn is_unread(chat: &ChatListEntry) -> bool {
    chat.unread_count > 0 || chat.is_marked_as_unread
}

/// The row for the archive with these chats, the last one first.
fn archive_vm(archived: &[ChatListEntry]) -> ArchiveVm {
    /// The most names it tells.
    const NAMES: usize = 8;

    let (mut chats, mut unread_names) = (String::new(), Vec::new());
    for chat in archived.iter().take(NAMES) {
        if !chats.is_empty() {
            chats.push_str(", ");
        }
        let start = chats.len();
        chats.push_str(&one_line(&chat.chat_name, usize::MAX));
        if is_unread(chat) {
            unread_names.push(start..chats.len());
        }
    }
    ArchiveVm {
        name: t!("chat-list-archive"),
        chats,
        unread_names,
        unread: archived.iter().filter(|chat| is_unread(chat)).count(),
    }
}

impl Session {
    /// The chat list as drawn.
    pub fn chat_list_vm(&self) -> ChatListVm {
        let open = self.open_chat_id();
        let main = self.store.chat_list();
        let archived = self.store.archived_chat_list();
        let row = self.config.chat_list.archive == Archive::Row;
        let folders = ChatFolderFilter::ALL
            .into_iter()
            .filter(|folder| !row || *folder != ChatFolderFilter::Archived)
            .map(|folder| {
                let list = if folder == ChatFolderFilter::Archived {
                    &archived
                } else {
                    &main
                };
                let unread: Vec<_> = list
                    .iter()
                    .filter(|c| folder == ChatFolderFilter::Archived || folder.matches(c))
                    .filter(|c| is_unread(c))
                    .collect();
                FolderVm {
                    folder,
                    label: folder.label(),
                    icon: folder_icon(folder),
                    unread: unread.len(),
                    muted: unread.iter().all(|chat| chat.is_muted),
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
        let searched = !self.sidebar.filter.trim().is_empty();
        let over_chats = row && self.sidebar.folder == ChatFolderFilter::All && !searched;
        let in_archive = row && self.sidebar.folder == ChatFolderFilter::Archived;
        ChatListVm {
            folders,
            archive: (over_chats && !archived.is_empty()).then(|| archive_vm(&archived)),
            inside: in_archive.then(|| t!("chat-list-archive")),
            chats,
            topics,
        }
    }

    fn chat_row_vm(&self, c: &ChatListEntry, open: i64, me: i64) -> ChatRowVm {
        let letters = self.config.chat_list.snippet;
        let draft = one_line(&self.store.draft(c.chat_id, None), letters);
        let (told, time, read) = c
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
                let time = self.format_short_timestamp(m.timestamp());
                (self.told(c, m, outgoing), time, read)
            })
            .unwrap_or((Default::default(), String::new(), ReadMark::None));
        let has_draft = !draft.is_empty();
        let (lead, snippet) = if has_draft {
            (String::new(), draft)
        } else {
            told
        };
        ChatRowVm {
            chat_id: c.chat_id,
            name: c.chat_name.clone(),
            kind: self
                .config
                .chat_list
                .kinds
                .then(|| kind_icon(c.kind))
                .flatten(),
            initials: initials(&c.chat_name, self.config.initials),
            avatar_seed: color_seed(c.chat_id),
            avatar: c
                .photo
                .as_ref()
                .and_then(|p| self.media.path(p.id).cloned()),
            online: c.is_online,
            selected: c.chat_id == open,
            time,
            read,
            lead,
            snippet,
            has_draft,
            unread: c.unread_count,
            unread_mentions: c.unread_mention_count,
            muted: c.is_muted,
            pinned: c.is_pinned,
        }
    }

    /// The last message `m` of `chat`: what is before it in a color of its own, and its text.
    fn told(&self, chat: &ChatListEntry, m: &MessageEntry, outgoing: bool) -> (String, String) {
        let ChatList {
            authors,
            media,
            snippet: letters,
            ..
        } = self.config.chat_list;
        let mut lead = Vec::new();
        if authors && chat.kind.is_group() {
            let name = if outgoing {
                Some(t!("bubble-you").to_owned())
            } else {
                self.store.sender_first_name(m.sender())
            };
            lead.extend(name.map(|name| format!("{name}:")));
        }
        let kind = m.media().filter(|_| media == Media::Colored);
        let snippet = match kind {
            None => m.pinned_strip_preview(letters),
            Some(kind) => {
                let caption = one_line(&m.caption().unwrap_or_default(), letters);
                let comma = if caption.is_empty() { "" } else { "," };
                lead.push(format!("{}{comma}", kind.name()));
                caption
            }
        };
        (lead.join(" "), snippet)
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
                            m.pinned_strip_preview(self.config.chat_list.snippet),
                            self.format_short_timestamp(m.timestamp()),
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
