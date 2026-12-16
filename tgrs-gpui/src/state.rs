//! Shared state types, commands, and events between the Tokio TDLib backend and GPUI.

use std::path::PathBuf;

use gpui::{Pixels, Point};
use libtgrs::{
    client::SendAs,
    model::{
        BlockedSender, InlineQueryResponse, Media, MessageEntry, NotificationOption,
        NotificationScope, NotificationSettings, NotificationTarget, PrivacyRules, PrivacySetting,
        PrivacySettings, ProfileChange, SessionEntry, SharedMediaFilter, StickerEntry,
        StickerSetEntry, StorageUsage,
    },
};

/// Interactive login step requested by TDLib.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthPrompt {
    /// Starting TDLib and checking session state.
    Connecting,
    /// Choose phone number or QR code login.
    Login,
    /// Waiting for confirmation via QR code link.
    QrCode {
        /// `tg://login?token=...` link.
        link: String,
        /// Crisp PNG bytes of the QR code for `gpui::img`.
        qr_png: Vec<u8>,
    },
    /// Verification code sent by Telegram.
    Code,
    /// Email address required by Telegram.
    EmailAddress,
    /// Email verification code.
    EmailCode,
    /// Two-step verification password.
    Password,
    /// New account registration (first + last name).
    Registration,
    /// Authorized and ready.
    Ready,
}

/// Answer sent back to the TDLib `Authenticator`.
#[derive(Debug, Clone)]
pub enum AuthAnswer {
    /// Phone number login.
    Phone(String),
    /// Switch to QR code login.
    QrCode,
    /// Plain text answer (code, password, email).
    Text(String),
    /// Registration first and last name.
    Registration(String, String),
}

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

/// Floating sticker picker popover state anchored above the composer.
#[derive(Debug, Clone, Default)]
pub struct StickerPopover {
    /// Whether the popover is visible.
    pub open: bool,
    /// Available sticker sets.
    pub sets: Vec<StickerSetEntry>,
    /// Currently selected sticker set.
    pub active_set: Option<StickerSetEntry>,
}

/// One row in the chronological chat timeline (`ListAlignment::Bottom`).
#[derive(Debug, Clone)]
pub enum TimelineRow {
    /// Per-day date separator pill (`Today`, `Dec 15`).
    DateDivider(String),
    /// A message entry at `msg_index` inside `TelegramApp::cached_messages`.
    Message {
        /// Index into `cached_messages`.
        msg_index: usize,
        /// True when continuing a consecutive group from the same sender within 10 minutes.
        is_grouped: bool,
    },
}

/// Commands dispatched from the GPUI UI thread to the Tokio backend.
#[derive(Debug)]
pub enum GuiCommand {
    /// Answer an interactive login step.
    Auth(AuthAnswer),
    /// Open a chat and load its recent history.
    OpenChat(i64),
    /// Load older history for the open chat.
    LoadMoreHistory,
    /// Select a forum topic (`None` = all messages).
    SelectTopic(Option<i32>),
    /// Send a text message (or edit an existing one).
    SendMessage {
        /// Message text.
        text: String,
        /// Optional message id to reply to.
        reply_to: Option<i64>,
        /// Optional message id to edit.
        edit_id: Option<i64>,
        /// Send silently.
        silent: bool,
    },
    /// Delete one or more messages.
    DeleteMessages {
        /// Chat id.
        chat_id: i64,
        /// Message ids.
        message_ids: Vec<i64>,
        /// Delete for everyone when true.
        revoke: bool,
    },
    /// Pin or unpin a message.
    PinMessage {
        /// Chat id.
        chat_id: i64,
        /// Message id.
        message_id: i64,
        /// Pin when true, unpin when false.
        pin: bool,
    },
    /// Forward one or more messages to another chat.
    ForwardMessages {
        /// Source chat id.
        from_chat_id: i64,
        /// Destination chat id.
        to_chat_id: i64,
        /// Message ids.
        message_ids: Vec<i64>,
    },
    /// Add or toggle a reaction on a message.
    SetReaction {
        /// Chat id.
        chat_id: i64,
        /// Message id.
        message_id: i64,
        /// Emoji string.
        emoji: String,
    },
    /// Copy a Telegram message link to the system clipboard.
    CopyMessageLink {
        /// Chat id.
        chat_id: i64,
        /// Message id.
        message_id: i64,
    },
    /// Open a file picker via XDG Desktop Portal.
    PickFiles,
    /// Paste files/image from clipboard.
    PasteAttachment,
    /// Send chosen files as photos or documents.
    SendFiles {
        /// File paths.
        paths: Vec<String>,
        /// Photos vs files.
        send_as: SendAs,
    },
    /// Open the media attached to a message via XDG Desktop Portal.
    OpenMedia(i64),
    /// Download and open an arbitrary `Media` item (e.g. from Shared Media browser)
    /// in the default external viewer via XDG Desktop Portal.
    OpenMediaItem(Media),
    /// Load shared media (photos, videos, files, links, music, voice, GIFs) for a chat.
    LoadSharedMedia {
        /// Target chat id.
        chat_id: i64,
        /// Media category filter.
        filter: SharedMediaFilter,
        /// Pagination cursor (`0` for first page).
        from_message_id: i64,
    },
    /// Save the media attached to a message to the downloads directory.
    SaveMedia(i64),
    /// Open an `http(s)://` URL via XDG Desktop Portal.
    OpenUrl(String),
    /// Download a preview/sticker file and notify GPUI with its local path.
    EnsureFileDownloaded {
        /// TDLib file id.
        file_id: i32,
        /// Existing local path if already downloaded.
        path: String,
    },
    /// Download a GIF/animation (`MediaKind::Animation`), transcode MP4/WebM to
    /// a cached animated WebP if needed, and notify GPUI so it plays in-app.
    EnsureAnimationReady {
        /// TDLib file id.
        file_id: i32,
        /// Existing local path if already downloaded.
        path: String,
    },
    /// Search messages in the open chat.
    SearchMessages(String),
    /// Load pinned messages for a chat.
    LoadPinnedMessages(i64),
    /// Load forum topics for a chat.
    LoadTopics(i64),
    /// Load installed sticker sets.
    LoadStickerSets,
    /// Load one sticker set by id.
    LoadStickerSet(i64),
    /// Send a sticker.
    SendSticker {
        /// Chat id.
        chat_id: i64,
        /// Sticker entry.
        sticker: StickerEntry,
    },
    /// Toggle mute on a chat.
    ToggleMute(i64),
    /// Toggle pin on a chat.
    TogglePinChat(i64),
    /// Toggle archive on a chat.
    ToggleArchive(i64),
    /// Toggle read/unread on a chat.
    ToggleRead(i64),
    /// Clear chat history.
    ClearHistory {
        /// Chat id.
        chat_id: i64,
        /// For everyone when true.
        for_everyone: bool,
    },
    /// Leave or delete a chat.
    LeaveChat(i64),
    /// Block or unblock a chat/sender.
    ToggleBlock(i64),
    /// Open a chat by `@username`.
    FindUsername(String),
    /// Load profile details for a chat.
    LoadProfile(i64),
    /// Apply a profile edit.
    #[allow(dead_code)]
    SaveProfile(ProfileChange),
    /// Load active sessions.
    LoadSessions,
    /// Terminate a session.
    TerminateSession(i64),
    /// Terminate all other sessions.
    TerminateAllOtherSessions,
    /// Load storage usage.
    LoadStorage,
    /// Clear TDLib cache.
    ClearCache(Option<i64>),
    /// Pause or resume a file transfer.
    ToggleTransfer(i32),
    /// Cancel a file transfer.
    #[allow(dead_code)]
    CancelTransfer(i32),
    /// Load blocked senders.
    LoadBlocked,
    /// Unblock a sender.
    UnblockSender(libtgrs::model::TdMessageSender),
    /// Load privacy settings.
    LoadPrivacy,
    /// Toggle read-date privacy.
    SetShowReadDate(bool),
    /// Cycle a privacy setting rule.
    SetPrivacyRules(PrivacySetting, PrivacyRules),
    /// Load notification settings.
    LoadNotificationSettings(Option<i64>),
    /// Update a notification option.
    SetNotificationOption(NotificationTarget, NotificationOption, bool),
    /// Save draft text for a chat.
    SaveDraft {
        /// Chat id.
        chat_id: i64,
        /// Draft text.
        text: String,
    },
    /// Query an inline bot (`@gif cat`, `@pic sunset`).
    QueryInlineBot {
        /// Active chat id.
        chat_id: i64,
        /// Bot username without `@`.
        bot_username: String,
        /// Query string after `@bot `.
        query: String,
        /// Pagination offset.
        offset: String,
    },
    /// Send a chosen inline bot result into the open chat.
    SendInlineResult {
        /// Active chat id.
        chat_id: i64,
        /// Inline query id.
        query_id: i64,
        /// Result id.
        result_id: String,
        /// Optional reply-to message id.
        reply_to: Option<i64>,
        /// Send silently.
        silent: bool,
    },
}

/// Events sent from the Tokio backend to the GPUI UI thread.
#[derive(Debug)]
pub enum GuiEvent {
    /// Auth prompt changed.
    AuthPrompt(AuthPrompt),
    /// Auth error message.
    AuthError(String),
    /// Shared `Store` changed; selectively refresh sidebar and/or timeline.
    StoreUpdated {
        /// Sidebar chat list changed.
        sidebar: bool,
        /// Open chat timeline changed.
        timeline: bool,
    },
    /// Status banner message (`text`, `is_error`).
    Status(String, bool),
    /// Files picked via XDG portal.
    FilesPicked(Vec<String>),
    /// Search results returned.
    SearchResults(Vec<MessageEntry>),
    /// Pinned messages loaded.
    PinnedLoaded(Vec<MessageEntry>),
    /// Shared media results loaded for the Chat Info browser.
    SharedMediaLoaded {
        /// Chat id.
        chat_id: i64,
        /// Tab filter.
        filter: SharedMediaFilter,
        /// Loaded messages.
        items: Vec<MessageEntry>,
        /// True if appending a pagination page.
        append: bool,
    },
    /// Sticker sets loaded.
    StickerSetsLoaded(Vec<StickerSetEntry>),
    /// Single sticker set loaded.
    StickerSetLoaded(StickerSetEntry),
    /// Active sessions loaded.
    SessionsLoaded(Vec<SessionEntry>),
    /// Storage usage loaded.
    StorageLoaded(StorageUsage),
    /// Blocked senders loaded.
    BlockedLoaded(Vec<BlockedSender>),
    /// Privacy settings loaded.
    PrivacyLoaded(PrivacySettings),
    /// Notification settings loaded.
    NotificationSettingsLoaded(NotificationSettings),
    /// Media/sticker file downloaded locally and ready for `gpui::img(path)`.
    FileReady {
        /// TDLib file id.
        file_id: i32,
        /// Local filesystem path.
        path: PathBuf,
    },
    /// Inline bot results loaded.
    InlineResultsLoaded(InlineQueryResponse),
    /// Inline bot query failed.
    InlineQueryFailed {
        /// Bot username.
        bot_username: String,
        /// Query text.
        query: String,
        /// Error message.
        message: String,
    },
}

/// Default notification scopes for settings UI.
pub const NOTIFICATION_SCOPES: [NotificationScope; 3] = [
    NotificationScope::PrivateChats,
    NotificationScope::Groups,
    NotificationScope::Channels,
];
