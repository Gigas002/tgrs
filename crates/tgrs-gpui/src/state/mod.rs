//! GPUI-specific view state types (`ContextMenu`, `ActiveOverlay`, `InlineQueryState`,
//! `StickerPopover`, `TimelineRow`), plus re-exports of the shared session types from
//! [`tgrs_app::bridge`].

use gpui::{Pixels, Point};
use tgrs_core::model::{
    BlockedSender, GlobalSearchHit, InlineQueryResponse, MessageEntry, NotificationSettings,
    PrivacySettings, ProfileField, SessionEntry, SharedMediaFilter, StickerSetEntry, StorageUsage,
};

pub use tgrs_app::bridge::{AuthAnswer, AuthPrompt, GuiCommand, GuiEvent, NOTIFICATION_SCOPES};

/// Cursor-anchored right-click context menu.
#[derive(Debug, Clone)]
pub enum ContextMenu {
    /// Right-clicked on a sidebar chat row.
    Chat {
        /// Target chat id.
        chat_id: i64,
        /// Window mouse position.
        position: Point<Pixels>,
    },
    /// Right-clicked on a message bubble.
    Message {
        /// Target chat id.
        chat_id: i64,
        /// Target message id.
        message_id: i64,
        /// Window mouse position.
        position: Point<Pixels>,
    },
}

/// Active side drawer / modal overlay for TUI-parity features.
#[derive(Debug, Clone, Default)]
pub enum ActiveOverlay {
    /// No drawer open.
    #[default]
    None,
    /// Main hamburger menu.
    MainMenu,
    /// Choose destination chat(s) to forward selected message(s) to.
    ForwardPicker {
        /// Source chat id.
        from_chat_id: i64,
        /// Message ids to forward.
        message_ids: Vec<i64>,
        /// When true, forward as a copy without the original author header.
        send_copy: bool,
    },
    /// Ask whether to send selected images as compressed photos or original files.
    SendAsPrompt {
        /// File paths queued to send.
        paths: Vec<String>,
    },
    /// In-chat message search.
    SearchMessages {
        /// Matching messages.
        results: Vec<MessageEntry>,
    },
    /// Global message search across all chats.
    GlobalSearch {
        /// Matching cross-chat hits.
        results: Vec<GlobalSearchHit>,
    },
    /// Pinned messages in the open chat.
    PinnedMessages {
        /// Pinned messages snapshot.
        messages: Vec<MessageEntry>,
    },
    /// Profile inspector & Shared Media browser for a chat / user.
    Profile {
        /// Chat id.
        chat_id: i64,
        /// Active Shared Media tab (Photos / Videos / Files / Links / Music / Voice / GIFs).
        active_tab: SharedMediaFilter,
        /// Loaded messages for the active Shared Media tab.
        items: Vec<MessageEntry>,
        /// True while waiting for TDLib to return the current tab.
        loading: bool,
    },
    /// Active Telegram sessions.
    Sessions {
        /// Loaded sessions.
        sessions: Vec<SessionEntry>,
    },
    /// Storage usage and cache cleanup.
    Storage {
        /// Loaded storage usage.
        usage: Option<StorageUsage>,
    },
    /// Active and recent file downloads/transfers.
    Downloads,
    /// Blocked users and chats.
    BlockedList {
        /// Loaded blocked senders.
        blocked: Vec<BlockedSender>,
    },
    /// Privacy & security settings.
    PrivacySettings {
        /// Loaded privacy settings.
        settings: Option<PrivacySettings>,
    },
    /// Notification settings.
    NotificationSettings {
        /// Loaded notification settings.
        settings: Option<NotificationSettings>,
    },
    /// Open a chat by `@username`.
    FindUsername,
    /// Edit own Telegram profile (first name, last name, bio, or username).
    EditProfile {
        /// Active profile field being edited.
        field: ProfileField,
    },
    /// Report a chat or message.
    Report {
        /// Chat id.
        chat_id: i64,
        /// Optional message id.
        message_id: Option<i64>,
    },
    /// Keyboard shortcuts & commands reference guide.
    CommandGuide,
}

/// Live state of an active `@bot query` inline-bot popup above the composer.
#[derive(Debug, Clone)]
pub struct InlineQueryState {
    /// Bot username without `@`.
    pub bot_username: String,
    /// Query text after `@bot `.
    pub query: String,
    /// Whether a request is currently in flight.
    pub loading: bool,
    /// Most recent response (if loaded).
    pub response: Option<InlineQueryResponse>,
    /// Last error from TDLib (if any).
    pub error: Option<String>,
}

/// Active tab inside the composer's floating Emoji / Stickers / GIFs popover.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PickerTab {
    /// Quick emoji insertion grid.
    Emoji,
    /// Installed Telegram sticker sets.
    #[default]
    Stickers,
    /// Quick `@gif` search shortcuts.
    Gifs,
}

/// Floating Emoji / Stickers / GIFs popover state anchored above the composer.
#[derive(Debug, Clone, Default)]
pub struct StickerPopover {
    /// Whether the popover is visible.
    pub open: bool,
    /// Active tab (`Emoji`, `Stickers`, `Gifs`).
    pub tab: PickerTab,
    /// Available sticker sets.
    pub sets: Vec<StickerSetEntry>,
    /// Currently selected sticker set.
    pub active_set: Option<StickerSetEntry>,
}

/// Active character-level text selection inside a single message bubble.
#[derive(Debug, Clone)]
pub struct TextSelectionState {
    /// Message owning the highlighted text.
    pub message_id: i64,
    /// Full message text (for slicing selected substring).
    pub text: String,
    /// Selection anchor byte offset.
    pub anchor: usize,
    /// Selection cursor byte offset.
    pub cursor: usize,
    /// True while left-mouse dragging to extend selection.
    pub dragging: bool,
}

impl TextSelectionState {
    /// Ordered UTF-8 byte range `start..end`.
    pub fn range(&self) -> std::ops::Range<usize> {
        self.anchor.min(self.cursor)..self.anchor.max(self.cursor)
    }

    /// Returns the highlighted substring when non-empty.
    pub fn selected_text(&self) -> Option<&str> {
        let r = self.range();
        if r.start < r.end && r.end <= self.text.len() {
            self.text.get(r)
        } else {
            None
        }
    }
}

/// One row in the chronological chat timeline (`ListAlignment::Bottom`).
#[derive(Debug, Clone)]
pub enum TimelineRow {
    /// Per-day date separator pill (`Today`, `Dec 15`).
    DateDivider(String),
    /// Unread messages divider bar (`N unread messages`).
    UnreadDivider(usize),
    /// A message entry at `msg_index` inside `TelegramApp::cached_messages`.
    Message {
        /// Index into `cached_messages`.
        msg_index: usize,
        /// True when continuing a consecutive group from the same sender within 10 minutes.
        is_grouped: bool,
        /// True when this is the final message in a consecutive sender group (anchors incoming avatar).
        is_last_in_group: bool,
    },
}
