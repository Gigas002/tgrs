use super::message::{MediaFile, MessageEntry};
use tgrs_i18n::t;

/// What a chat is, for its icon.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ChatKind {
    /// A private chat with a person.
    #[default]
    Private,
    /// A private chat with a bot.
    Bot,
    /// The chat with yourself.
    Saved,
    /// An end-to-end encrypted private chat.
    Secret,
    /// A basic group or a supergroup.
    Group,
    /// A channel.
    Channel,
    /// Not a chat: the row standing for the Archive chat list.
    Archive,
}

impl ChatKind {
    /// The icon shown before the chat's name.
    pub fn icon(self) -> &'static str {
        match self {
            Self::Private => "👤",
            Self::Bot => "🤖",
            Self::Saved => "🔖",
            Self::Secret => "🔒",
            Self::Group => "👥",
            Self::Channel => "📢",
            Self::Archive => "📦",
        }
    }

    /// Whether messages in the chat can come from several people.
    pub fn is_group(self) -> bool {
        self == Self::Group
    }
}

/// One row of a chat list, built from the store's chat indexes.
#[derive(Debug, Clone, Default)]
pub struct ChatListEntry {
    /// The chat.
    pub chat_id: i64,
    /// The chat's title.
    pub chat_name: String,
    /// The newest message, if loaded.
    pub last_message: Option<MessageEntry>,
    /// The other party's user ID for a private chat, if known.
    pub user_id: Option<i64>,
    /// Whether the other party of a private chat is currently online.
    pub is_online: bool,
    /// Marked as unread by the user.
    pub is_marked_as_unread: bool,
    /// Unread messages.
    pub unread_count: i32,
    /// Whether this chat is pinned in its chat list.
    pub is_pinned: bool,
    /// Identifier of the last read incoming message.
    pub last_read_inbox_message_id: Option<i64>,
    /// Identifier of the last read outgoing message.
    pub last_read_outbox_message_id: Option<i64>,
    /// Private chat, group or channel.
    pub kind: ChatKind,
    /// Notifications are turned off.
    pub is_muted: bool,
    /// Unread messages that mention you.
    pub unread_mention_count: i32,
    /// Shown instead of the last message (the archive row lists its chats).
    pub summary: Option<String>,
    /// The text of an unsent message; empty if none.
    pub draft: String,
    /// Small chat/user avatar photo, if set.
    pub photo: Option<MediaFile>,
}

/// What the chat actions see of a chat: its state, which they toggle.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChatState {
    /// The chat.
    pub chat_id: i64,
    /// The chat's title.
    pub title: String,
    /// Private chat, group or channel.
    pub kind: ChatKind,
    /// Notifications are turned off.
    pub is_muted: bool,
    /// The chat is in the Archive chat list.
    pub is_archived: bool,
    /// The chat is pinned in its chat list (the main one or the archive).
    pub is_pinned: bool,
    /// The chat has unread messages or is marked as unread.
    pub is_unread: bool,
    /// The newest message, read when the chat is marked as read; 0 if none.
    pub last_message_id: i64,
    /// The other party of a private or secret chat is on your block list.
    pub is_blocked: bool,
    /// Its messages can be deleted, at least for you.
    pub can_clear_history: bool,
    /// Its messages can be deleted for everyone in it too.
    pub can_clear_history_for_everyone: bool,
}

impl ChatState {
    /// Whether the chat is with someone who can be blocked: a person or a
    /// bot, not yourself or a group.
    pub fn is_blockable(&self) -> bool {
        matches!(
            self.kind,
            ChatKind::Private | ChatKind::Bot | ChatKind::Secret
        )
    }

    /// Whether leaving is how the chat goes away: groups and channels are
    /// left, other chats are deleted.
    pub fn is_left(&self) -> bool {
        matches!(self.kind, ChatKind::Group | ChatKind::Channel)
    }
}

/// Why a chat can't move among the pinned chats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinMoveError {
    /// The chat isn't pinned; only pinned chats have an order to change.
    NotPinned,
    /// The chat is already the first (moving up) or the last (moving down).
    AtEdge,
}

/// Built-in chat list folder/category tabs shared across frontends.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ChatFolderFilter {
    /// All main chats.
    #[default]
    All,
    /// Unread chats (or marked unread).
    Unread,
    /// Private, secret, saved, and bot chats.
    Personal,
    /// Basic groups and supergroups.
    Groups,
    /// Broadcast channels.
    Channels,
    /// Archived chat list.
    Archived,
}

impl ChatFolderFilter {
    /// Every built-in folder tab in display order.
    pub const ALL: [Self; 6] = [
        Self::All,
        Self::Unread,
        Self::Personal,
        Self::Groups,
        Self::Channels,
        Self::Archived,
    ];

    /// Short tab label shown in the sidebar.
    pub fn label(self) -> &'static str {
        match self {
            Self::All => t!("chat-all"),
            Self::Unread => t!("chat-unread"),
            Self::Personal => t!("chat-personal"),
            Self::Groups => t!("chat-groups"),
            Self::Channels => t!("chat-channels"),
            Self::Archived => t!("chat-archive"),
        }
    }

    /// Whether `entry` belongs to this folder filter (for non-archive lists).
    pub fn matches(self, entry: &ChatListEntry) -> bool {
        match self {
            Self::All | Self::Archived => true,
            Self::Unread => entry.unread_count > 0 || entry.is_marked_as_unread,
            Self::Personal => matches!(
                entry.kind,
                ChatKind::Private | ChatKind::Bot | ChatKind::Saved | ChatKind::Secret
            ),
            Self::Groups => entry.kind == ChatKind::Group,
            Self::Channels => entry.kind == ChatKind::Channel,
        }
    }
}

/// The pinned chats, `pinned` top first, after moving `chat_id` one place up
/// or down.
pub fn move_pinned(pinned: &[i64], chat_id: i64, up: bool) -> Result<Vec<i64>, PinMoveError> {
    let index = pinned
        .iter()
        .position(|id| *id == chat_id)
        .ok_or(PinMoveError::NotPinned)?;
    let other = if up {
        index.checked_sub(1)
    } else {
        Some(index + 1).filter(|other| *other < pinned.len())
    }
    .ok_or(PinMoveError::AtEdge)?;
    let mut moved = pinned.to_vec();
    moved.swap(index, other);
    Ok(moved)
}

/// What underlying peer a chat represents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChatPeerKind {
    /// Private chat with `user_id`.
    Private {
        /// The user id.
        user_id: i64,
    },
    /// End-to-end encrypted secret chat with `user_id`.
    Secret {
        /// Secret chat id.
        secret_chat_id: i32,
        /// The user id.
        user_id: i64,
    },
    /// Legacy basic group.
    BasicGroup {
        /// Basic group id.
        group_id: i64,
    },
    /// Supergroup or broadcast channel.
    Supergroup {
        /// Supergroup id.
        group_id: i64,
        /// True for broadcast channels.
        is_channel: bool,
    },
}

impl Default for ChatPeerKind {
    fn default() -> Self {
        Self::Private { user_id: 0 }
    }
}

/// A chat's position inside a chat list (Main, Archive, or Folder).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ChatPosition {
    /// Which chat list this position belongs to.
    pub list: super::td_enums::TdChatList,
    /// Sort order (higher appears first; `0` means absent from the list).
    pub order: i64,
    /// Whether the chat is pinned in this list.
    pub is_pinned: bool,
}

/// A chat at its place in a chat list; sorts highest `order` first, then highest `chat_id`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OrderedChat {
    /// The chat id.
    pub chat_id: i64,
    /// Its position in the list.
    pub position: ChatPosition,
}

impl PartialOrd for OrderedChat {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for OrderedChat {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        use super::td_enums::TdChatList;
        fn list_key(list: TdChatList) -> (u8, i32) {
            match list {
                TdChatList::Main => (0, 0),
                TdChatList::Archive => (1, 0),
                TdChatList::Folder(id) => (2, id),
            }
        }
        other
            .position
            .order
            .cmp(&self.position.order)
            .then_with(|| other.chat_id.cmp(&self.chat_id))
            .then_with(|| other.position.is_pinned.cmp(&self.position.is_pinned))
            .then_with(|| list_key(self.position.list).cmp(&list_key(other.position.list)))
    }
}

/// Backend-neutral cached chat record stored in [`crate::store::Store`].
#[derive(Debug, Clone, Default)]
pub struct ChatRecord {
    /// Chat identifier.
    pub id: i64,
    /// Chat title.
    pub title: String,
    /// Underlying peer kind and id.
    pub peer: ChatPeerKind,
    /// Small chat photo, if set.
    pub photo: Option<MediaFile>,
    /// Most recent message in the chat, if known.
    pub last_message: Option<MessageEntry>,
    /// Chat list positions (Main, Archive, folders).
    pub positions: Vec<ChatPosition>,
    /// Last read incoming message id.
    pub last_read_inbox_message_id: i64,
    /// Last read outgoing message id.
    pub last_read_outbox_message_id: i64,
    /// Number of unread messages.
    pub unread_count: i32,
    /// Number of unread mentions/replies.
    pub unread_mention_count: i32,
    /// Number of unread reactions on your messages in this chat.
    pub unread_reaction_count: i32,
    /// Explicitly marked unread by the user.
    pub is_marked_as_unread: bool,
    /// Notifications muted.
    pub is_muted: bool,
    /// Blocked on the user's main block list.
    pub is_blocked: bool,
    /// History can be deleted for self.
    pub can_be_deleted_only_for_self: bool,
    /// History can be deleted for everyone.
    pub can_be_deleted_for_all_users: bool,
    /// Unsent draft text, if any.
    pub draft: String,
}

/// Cached basic group summary.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BasicGroupRecord {
    /// Basic group id.
    pub id: i64,
    /// Number of members.
    pub member_count: i32,
}

/// One member in a basic group's full info.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BasicGroupMemberRecord {
    /// Member user id.
    pub user_id: i64,
    /// Role badge (e.g. "Owner", "Admin"), if any.
    pub role: Option<String>,
}

/// Cached basic group full info.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BasicGroupFullRecord {
    /// Group description.
    pub description: String,
    /// Known members.
    pub members: Vec<BasicGroupMemberRecord>,
}

/// Cached supergroup or channel summary.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SupergroupRecord {
    /// Supergroup id.
    pub id: i64,
    /// Active public usernames.
    pub active_usernames: Vec<String>,
    /// Member/subscriber count.
    pub member_count: i32,
    /// True if this supergroup is a forum with topics.
    pub is_forum: bool,
    /// True if this is a broadcast channel.
    pub is_channel: bool,
}

/// Cached supergroup or channel full info.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SupergroupFullRecord {
    /// Channel/supergroup description.
    pub description: String,
    /// Member/subscriber count.
    pub member_count: i32,
}
