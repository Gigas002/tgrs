//! The chat list: the folder rail, the chat rows and a forum's topics.

use std::{ops::Range, path::PathBuf};
use tgrs_i18n::t;

use tgrs_core::model::{
    ChatFolderFilter, ChatKind, ChatListEntry, MediaKind, MessageEntry, TdMessageSender, one_line,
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
    /// Who wrote the last message, if a `sign` is after that.
    pub author: String,
    /// What stands for its media.
    pub sign: Option<SignVm>,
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

/// What stands for the media of a last message, before its words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignVm {
    /// Small pictures, more than one of an album.
    Pictures(Vec<SmallPictureVm>),
    /// What kind of file it is.
    Icon(Icon),
}

/// A small picture of a last message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmallPictureVm {
    /// It.
    pub base64: String,
    /// It is round.
    pub is_round: bool,
    /// It is of a video.
    pub is_video: bool,
}

impl SmallPictureVm {
    /// That of `media`, if it has one.
    fn new(media: &tgrs_core::model::Media) -> Option<Self> {
        use MediaKind::{Audio, Sticker, Video, VideoNote};

        let kind = media.kind;
        let picture = media.minithumbnail.as_ref();
        let base64 = picture.filter(|_| !matches!(kind, Audio | Sticker))?;
        Some(Self {
            base64: base64.clone(),
            is_round: kind == VideoNote,
            is_video: matches!(kind, Video | VideoNote),
        })
    }
}

impl SignVm {
    /// What stands for `media`, if anything does.
    fn new(media: &tgrs_core::model::Media) -> Option<Self> {
        if let Some(picture) = SmallPictureVm::new(media) {
            return Some(Self::Pictures(vec![picture]));
        }
        match media.kind {
            MediaKind::Audio => Some(Self::Icon(Icon::Music)),
            MediaKind::Document => Some(Self::Icon(Icon::File)),
            _ => None,
        }
    }
}

/// What the messages of an album are, as `3 photos`.
fn album_name(album: &[MessageEntry]) -> String {
    let kinds = || {
        album
            .iter()
            .filter_map(|message| Some(message.media()?.kind))
    };
    let of = |kind| kinds().filter(|it| *it == kind).count();
    let (photos, videos) = (of(MediaKind::Photo), of(MediaKind::Video));
    let (audio, all) = (of(MediaKind::Audio), kinds().count());
    match (photos, videos, audio) {
        (0, 0, 0) => t!("profile-count-files", count = all),
        (0, 0, audio) => t!("profile-count-music", count = audio),
        (photos, 0, _) => t!("profile-count-photos", count = photos),
        (0, videos, _) => t!("profile-count-videos", count = videos),
        (photos, videos, _) => t!("chat-list-album", count = photos + videos),
    }
}

/// A last message as it is told: see the fields of [`ChatRowVm`].
#[derive(Debug, Default)]
struct Told {
    author: String,
    sign: Option<SignVm>,
    lead: String,
    snippet: String,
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
    /// Who wrote its last message, if a `sign` is after that.
    pub author: String,
    /// What stands for the media of that.
    pub sign: Option<SignVm>,
    /// What is before that in a color of its own, as in the list of chats.
    pub lead: String,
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
                (
                    self.told(c.chat_id, c.kind.is_group(), m, outgoing),
                    time,
                    read,
                )
            })
            .unwrap_or((Default::default(), String::new(), ReadMark::None));
        let has_draft = !draft.is_empty();
        let told = if has_draft {
            Told {
                snippet: draft,
                ..Told::default()
            }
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
            author: told.author,
            sign: told.sign,
            lead: told.lead,
            snippet: told.snippet,
            has_draft,
            unread: c.unread_count,
            unread_mentions: c.unread_mention_count,
            muted: c.is_muted,
            pinned: c.is_pinned,
        }
    }

    /// The last message `m` of the chat `chat_id`, which `is_group` or not.
    fn told(&self, chat_id: i64, is_group: bool, m: &MessageEntry, outgoing: bool) -> Told {
        let ChatList {
            authors,
            media,
            snippet: letters,
            ..
        } = self.config.chat_list;
        let author = if !authors || !is_group {
            None
        } else if outgoing {
            Some(t!("bubble-you").to_owned())
        } else {
            self.store.sender_first_name(m.sender())
        };
        let author = author.map(|name| format!("{name}:")).unwrap_or_default();
        let Some(kind) = m.media().filter(|_| media != Media::Emoji) else {
            return Told {
                lead: author,
                snippet: m.pinned_strip_preview(letters),
                ..Told::default()
            };
        };
        let album = self.albums.of(chat_id, m);
        if !album.is_empty() && media == Media::Pictures {
            return Self::told_of(album, author, letters);
        }
        let snippet = one_line(&m.caption().unwrap_or_default(), letters);
        let sign = SignVm::new(kind).filter(|_| media == Media::Pictures);
        let has_caption = !snippet.is_empty();
        let name = match &sign {
            Some(SignVm::Pictures(_)) if has_caption => String::new(),
            _ if has_caption => format!("{},", kind.name()),
            _ => kind.name().to_owned(),
        };
        // A picture stands for a round video message
        let is_unheard = media == Media::Pictures && self.is_unheard(chat_id, m);
        let name = if is_unheard && kind.kind == MediaKind::Voice {
            format!("• {name}")
        } else {
            name
        };
        if sign.is_none() && !author.is_empty() {
            return Told {
                lead: format!("{author} {name}"),
                snippet,
                ..Told::default()
            };
        }
        Told {
            author,
            sign,
            lead: name,
            snippet,
        }
    }

    /// An `album` after its `author`: the words of the message that has some, if it is the only
    /// one, and at most so many `letters` of them.
    fn told_of(album: &[MessageEntry], author: String, letters: usize) -> Told {
        /// The most pictures there are for one.
        const PICTURES: usize = 3;
        let words = album.iter().filter_map(MessageEntry::caption);
        let words: Vec<_> = words.filter(|words| !words.is_empty()).collect();
        let snippet = match &words[..] {
            [only] => one_line(only, letters),
            _ => String::new(),
        };
        let name = if snippet.is_empty() {
            album_name(album)
        } else {
            String::new()
        };
        let media = album.iter().filter_map(MessageEntry::media);
        let pictures: Vec<_> = media
            .filter_map(SmallPictureVm::new)
            .take(PICTURES)
            .collect();
        if pictures.is_empty() {
            return Told {
                lead: [author, name].join(" ").trim().to_owned(),
                snippet,
                ..Told::default()
            };
        }
        Told {
            author,
            sign: Some(SignVm::Pictures(pictures)),
            lead: name,
            snippet,
        }
    }

    fn topic_list_vm(&self, chat_id: i64) -> TopicListVm {
        let open_topic = self.store.open_topic_id();
        let topics: Vec<TopicRowVm> = self
            .store
            .open_chat_topics_snapshot()
            .into_iter()
            .map(|t| {
                let me = self.store.me();
                let last = t.last_message.as_ref();
                let (told, time) = last
                    .map(|m| {
                        let outgoing = m.sender() == TdMessageSender::User(me);
                        let time = self.format_short_timestamp(m.timestamp());
                        (self.told(chat_id, true, m, outgoing), time)
                    })
                    .unwrap_or_default();
                TopicRowVm {
                    topic_id: t.topic_id,
                    selected: open_topic == Some(t.topic_id),
                    name: t.name,
                    time,
                    author: told.author,
                    sign: told.sign,
                    lead: told.lead,
                    snippet: told.snippet,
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
