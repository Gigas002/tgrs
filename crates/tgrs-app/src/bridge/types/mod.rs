//! Toolkit-agnostic command, event, and authentication types shared between
//! the Tokio session backend and GUI frontends.

use std::path::PathBuf;

use tgrs_client::{LoginDetails, SendAs};
use tgrs_core::model::{
    BlockedSender, ChatCommand, ChatSearchFilter, GlobalSearchHit, InlineQueryResponse,
    LinkPreviewOptions, Media, MediaCounts, MessageEntry, MessageTopicRef, NotificationOption,
    NotificationSettings, NotificationTarget, PrivacyRules, PrivacySetting, PrivacySettings,
    ProfileChange, ProfileField, ReportStep, SessionEntry, SharedMediaFilter, SignInAlert,
    StickerEntry, StickerSetEntry, StorageUsage, TdMessageSender, TextQuote, TransferPurpose,
};

/// Interactive login step requested by TDLib.
#[derive(Clone, PartialEq, Eq)]
pub enum AuthPrompt {
    /// Starting TDLib and checking session state.
    Connecting,
    /// Choose phone number or QR code login.
    Login,
    /// Waiting for confirmation via QR code link.
    QrCode {
        /// `tg://login?token=...` link.
        link: String,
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

impl std::fmt::Debug for AuthPrompt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Connecting => f.write_str("Connecting"),
            Self::Login => f.write_str("Login"),
            Self::QrCode { .. } => f
                .debug_struct("QrCode")
                .field("link", &"<redacted>")
                .finish(),
            Self::Code => f.write_str("Code"),
            Self::EmailAddress => f.write_str("EmailAddress"),
            Self::EmailCode => f.write_str("EmailCode"),
            Self::Password => f.write_str("Password"),
            Self::Registration => f.write_str("Registration"),
            Self::Ready => f.write_str("Ready"),
        }
    }
}

/// Answer sent back to the TDLib `Authenticator`.
#[derive(Clone, PartialEq)]
pub enum AuthAnswer {
    /// Phone number login.
    Phone(String),
    /// Switch to QR code login.
    QrCode,
    /// Plain text answer (code, password, email).
    Text(String),
    /// Registration first and last name.
    Registration(String, String),
    /// Send the login code again, another way.
    ResendCode,
}

impl std::fmt::Debug for AuthAnswer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Phone(_) => f.write_str("Phone(<redacted>)"),
            Self::QrCode => f.write_str("QrCode"),
            Self::Text(_) => f.write_str("Text(<redacted>)"),
            Self::Registration(_, _) => f.write_str("Registration(<redacted>)"),
            Self::ResendCode => f.write_str("ResendCode"),
        }
    }
}

/// A file that tgrs reads its settings from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnFile {
    /// `config.toml`.
    Config,
    /// `theme.toml`.
    Theme,
}

/// What a frontend asks of the backend.
#[derive(Debug, Clone, PartialEq)]
pub enum BackendCommand {
    /// Answer an interactive login step.
    Auth(AuthAnswer),
    /// Open a chat and load its recent history.
    OpenChat(i64),
    /// Load more chats of the main list, or of the archive (`true`).
    LoadMoreChats(bool),
    /// Load the album that the last message of a chat is in, then
    /// [`BackendEvent::AlbumLoaded`].
    LoadAlbum {
        /// The chat.
        chat_id: i64,
        /// That message.
        message_id: i64,
    },
    /// Load older history for the open chat.
    LoadMoreHistory,
    /// Load history newer than what's loaded, after a jump back.
    LoadNewerHistory,
    /// Load the history around a message of the open chat, then
    /// [`BackendEvent::JumpToMessage`].
    JumpToMessage(i64),
    /// Mark the open chat's messages read.
    ViewMessages,
    /// Tell the open chat we're typing; sent every few seconds at most.
    Typing,
    /// Select a forum topic (`None` = all messages).
    SelectTopic(Option<i32>),
    /// Send a text message (or edit an existing one).
    SendMessage {
        /// Message text.
        text: String,
        /// Optional message id to reply to.
        reply_to: Option<i64>,
        /// Optional quoted excerpt from the replied-to message.
        reply_quote: Option<TextQuote>,
        /// Optional message id to edit.
        edit_id: Option<i64>,
        /// Send silently.
        silent: bool,
        /// WebPage link preview options.
        link_preview: LinkPreviewOptions,
    },
    /// Replace the media attachment of an existing sent message.
    ReplaceMessageMedia {
        /// Chat id.
        chat_id: i64,
        /// Message id to edit.
        message_id: i64,
        /// Local path to replacement file.
        path: String,
        /// Whether to send as compressed photo or original document.
        send_as: SendAs,
        /// Caption to preserve or set.
        caption: String,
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
        /// Pin without notifying chat members.
        silent: bool,
        /// Pin only for yourself in private chats.
        only_for_self: bool,
    },
    /// Forward one or more messages to another chat.
    ForwardMessages {
        /// Source chat id.
        from_chat_id: i64,
        /// Destination chat id.
        to_chat_id: i64,
        /// Message ids.
        message_ids: Vec<i64>,
        /// Send as a copy without the original author header.
        send_copy: bool,
        /// Drop captions from forwarded media messages.
        drop_captions: bool,
        /// Target forum topic, if forwarding into a forum.
        topic: Option<MessageTopicRef>,
        /// Optional comment text sent right after forwarding.
        comment: Option<String>,
    },
    /// Copy arbitrary text to the system clipboard.
    CopyText(String),
    /// Copy a message's image attachment to the system clipboard.
    CopyImage(i64),
    /// Reveal a message's downloaded media file in the system file manager.
    ShowInFolder(i64),
    /// Fetch available emoji reactions for a message.
    LoadReactions {
        /// Chat id.
        chat_id: i64,
        /// Message id.
        message_id: i64,
    },
    /// Add or toggle a reaction on a message.
    SetReaction {
        /// Chat id.
        chat_id: i64,
        /// Message id.
        message_id: i64,
        /// Emoji string.
        emoji: String,
        /// Add it, or take it back.
        add: bool,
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
    /// The same, unless there is text on the clipboard.
    PasteIfNoText,
    /// Send chosen files as photos or documents, with an optional caption.
    SendFiles {
        /// File paths.
        paths: Vec<String>,
        /// Photos vs files.
        send_as: SendAs,
        /// Optional caption attached to the first file/album item.
        caption: String,
        /// Optional message id to reply to.
        reply_to: Option<i64>,
        /// Send silently.
        silent: bool,
        /// Blur photos/videos behind a Telegram media spoiler.
        has_spoiler: bool,
    },
    /// Open the media attached to a message via XDG Desktop Portal.
    OpenMedia(i64),
    /// Download and open an arbitrary [`Media`] item in the default external viewer.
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
    /// Count the shared media of a chat of each kind.
    CountSharedMedia(i64),
    /// Save the media attached to a message to the downloads directory.
    SaveMedia(i64),
    /// Open an `http(s)://` URL via XDG Desktop Portal.
    OpenUrl(String),
    /// Open the file with some of tgrs's settings, or the folder where it belongs.
    OpenOwnFile(OwnFile),
    /// Download a preview/sticker file and notify the UI with its local path.
    EnsureFileDownloaded {
        /// TDLib file id.
        file_id: i32,
        /// Existing local path if already downloaded.
        path: String,
    },
    /// Search messages in the open chat.
    SearchMessages(String),
    /// Search messages in the open chat with explicit sender and/or date range filters.
    SearchMessagesFiltered {
        /// Text query (may be empty when filtering by sender/date only).
        query: String,
        /// Sender and date bounds.
        filter: ChatSearchFilter,
    },
    /// Search messages globally across all chats.
    SearchGlobalMessages(String),
    /// Find and jump to the next unread `@mention` or reply in a chat.
    JumpNextUnreadMention(i64),
    /// Find and jump to the next message with an unread reaction in a chat.
    JumpNextUnreadReaction(i64),
    /// Load the open chat's pinned messages.
    LoadPinnedMessages,
    /// Load official sponsored messages for a channel chat.
    LoadSponsoredMessages(i64),
    /// Tell Telegram that a sponsored message in a channel was viewed.
    ViewSponsoredMessage {
        /// Channel chat id.
        chat_id: i64,
        /// Sponsored message id.
        message_id: i64,
    },
    /// Tell Telegram that a sponsored message was clicked and open its destination.
    ClickSponsoredMessage {
        /// Channel chat id.
        chat_id: i64,
        /// Sponsored message id.
        message_id: i64,
        /// Sponsor destination URL to open, if non-empty.
        url: String,
    },
    /// Load the open forum's topics.
    LoadTopics,
    /// Load installed sticker sets.
    LoadStickerSets,
    /// Load one sticker set by id.
    LoadStickerSet(i64),
    /// Send a sticker to the open chat.
    SendSticker {
        /// Sticker entry.
        sticker: StickerEntry,
        /// Optional message id to reply to.
        reply_to: Option<i64>,
        /// Send silently.
        silent: bool,
    },
    /// Do something to a chat; what can't be done to it says why.
    Chat {
        /// What to do.
        command: ChatCommand,
        /// The chat.
        chat_id: i64,
    },
    /// Reorder a pinned chat up or down within its chat list (Main or Archive).
    MovePinnedChat {
        /// Pinned chat id.
        chat_id: i64,
        /// `true` moves up, `false` moves down.
        up: bool,
    },
    /// One step of reporting a chat or messages; [`BackendEvent::ReportStepped`] answers.
    Report(ReportRequest),
    /// Look a chat up by `@username`, then [`BackendEvent::OpenChat`].
    FindUsername(String),
    /// Load profile details for a chat.
    LoadProfile(i64),
    /// Apply profile edits, in order, up to the first that fails.
    SaveProfile(Vec<ProfileChange>),
    /// Load active sessions.
    LoadSessions,
    /// Log a session out.
    TerminateSession {
        /// The session.
        id: i64,
        /// Its name, to tell how it went.
        name: String,
    },
    /// Confirm that a new session is ours.
    ConfirmSession {
        /// The session.
        id: i64,
        /// Its name, to tell how it went.
        name: String,
    },
    /// Terminate all other sessions.
    TerminateAllOtherSessions,
    /// Load storage usage.
    LoadStorage,
    /// Clear the cache.
    ClearCache(Option<i64>),
    /// Trim TDLib's cache to the limits in `[media]`.
    TrimCache,
    /// Pause a download, keeping what was downloaded.
    PauseTransfer(i32),
    /// Resume a paused download or start a finished one again, to open or save it.
    ResumeTransfer(i32, TransferPurpose),
    /// Stop following finished downloads.
    ClearFinishedTransfers,
    /// Cancel a file transfer.
    CancelTransfer(i32),
    /// Load blocked senders.
    LoadBlocked,
    /// Unblock a sender.
    UnblockSender(TdMessageSender),
    /// Load privacy settings.
    LoadPrivacy,
    /// Toggle read-date privacy.
    SetShowReadDate(bool),
    /// Cycle a privacy setting rule.
    SetPrivacyRules(PrivacySetting, PrivacyRules),
    /// Load notification settings.
    LoadNotificationSettings(Option<i64>),
    /// Mute `chat_id` for a specific duration (`0` = unmute).
    #[cfg(feature = "timed-ttl")]
    MuteChatFor {
        /// Target chat id.
        chat_id: i64,
        /// Mute duration in seconds (`0` = unmute).
        duration_secs: i32,
    },
    /// Set per-chat auto-delete timer in seconds (`0` disables).
    #[cfg(feature = "timed-ttl")]
    SetChatAutoDelete {
        /// Target chat id.
        chat_id: i64,
        /// Timer in seconds.
        ttl_secs: i32,
    },
    /// Load global default auto-delete TTL and account self-destruct TTL.
    #[cfg(feature = "timed-ttl")]
    LoadTtlSettings,
    /// Set global default auto-delete TTL in seconds (`0` disables).
    #[cfg(feature = "timed-ttl")]
    SetDefaultAutoDelete(i32),
    /// Set account self-destruct inactivity period in days.
    #[cfg(feature = "timed-ttl")]
    SetAccountTtlDays(i32),
    /// Fetch members who read `message_id` in `chat_id`.
    #[cfg(feature = "timed-ttl")]
    LoadReadParticipants {
        /// Chat id.
        chat_id: i64,
        /// Message id.
        message_id: i64,
    },
    /// Load the user's Telegram contacts book.
    #[cfg(feature = "contacts")]
    LoadContacts,
    /// Add or import a contact.
    #[cfg(feature = "contacts")]
    AddContact {
        /// Known Telegram user id (`0` to import by phone number).
        user_id: i64,
        /// Phone number (may be empty if adding an existing Telegram user by id).
        phone: String,
        /// First name.
        first_name: String,
        /// Last name.
        last_name: String,
    },
    /// Remove a contact by Telegram user id.
    #[cfg(feature = "contacts")]
    DeleteContact(i64),
    /// Share a contact card into `chat_id`.
    #[cfg(feature = "contacts")]
    ShareContact {
        /// Target chat id.
        chat_id: i64,
        /// Contact card to send.
        contact: tgrs_core::model::MessageContact,
    },
    /// Send a scheduled message into `chat_id`.
    #[cfg(feature = "scheduled-messages")]
    SendScheduledMessage {
        /// Target chat id.
        chat_id: i64,
        /// Message text.
        text: String,
        /// Schedule time or when-online.
        spec: tgrs_core::model::ScheduleSpec,
    },
    /// Load pending scheduled messages for `chat_id`.
    #[cfg(feature = "scheduled-messages")]
    LoadScheduledMessages(i64),
    /// Immediately send pending scheduled messages.
    #[cfg(feature = "scheduled-messages")]
    SendScheduledNow {
        /// Chat id.
        chat_id: i64,
        /// Message ids.
        message_ids: Vec<i64>,
    },
    /// Delete pending scheduled messages.
    #[cfg(feature = "scheduled-messages")]
    DeleteScheduledMessages {
        /// Chat id.
        chat_id: i64,
        /// Message ids.
        message_ids: Vec<i64>,
    },
    /// Press a bot inline keyboard callback button.
    #[cfg(feature = "bot-keyboards")]
    PressBotCallback {
        /// Chat id.
        chat_id: i64,
        /// Message id.
        message_id: i64,
        /// Opaque callback payload bytes.
        data: Vec<u8>,
    },
    /// Load websites logged in via Telegram Login Widget.
    #[cfg(feature = "extended-profile")]
    LoadWebSessions,
    /// Disconnect one connected website by `hash`.
    #[cfg(feature = "extended-profile")]
    DisconnectWebSession(i64),
    /// Disconnect all connected websites.
    #[cfg(feature = "extended-profile")]
    DisconnectAllWebSessions,
    /// Update or clear the user's birthday.
    #[cfg(feature = "extended-profile")]
    UpdateBirthday(Option<tgrs_core::model::Birthdate>),
    /// Link or unlink a personal channel on the user's profile.
    #[cfg(feature = "extended-profile")]
    UpdatePersonalChannel(Option<i64>),
    /// Update or clear the user's profile accent color.
    #[cfg(feature = "extended-profile")]
    UpdateProfileColor(Option<i32>),
    /// Load Telegram Cloud Themes (`account.getThemes`).
    #[cfg(feature = "tdesktop-theme")]
    LoadCloudThemes,
    /// Install a Telegram Cloud Theme (`account.installTheme`).
    #[cfg(feature = "tdesktop-theme")]
    InstallCloudTheme {
        /// Theme id.
        id: i64,
        /// Theme access hash.
        access_hash: i64,
        /// Dark/Night base theme.
        is_dark: bool,
    },
    /// Create a new Telegram Cloud Theme (`account.createTheme`).
    #[cfg(feature = "tdesktop-theme")]
    CreateCloudTheme(tgrs_core::model::CloudThemeDraft),
    /// Update an existing Telegram Cloud Theme (`account.updateTheme`).
    #[cfg(feature = "tdesktop-theme")]
    UpdateCloudTheme {
        /// Theme id.
        id: i64,
        /// Theme access hash.
        access_hash: i64,
        /// Updated draft fields.
        draft: tgrs_core::model::CloudThemeDraft,
    },
    /// Save or unsave a Telegram Cloud Theme (`account.saveTheme`).
    #[cfg(feature = "tdesktop-theme")]
    SaveCloudTheme {
        /// Theme id.
        id: i64,
        /// Theme access hash.
        access_hash: i64,
        /// True to unsave, false to save.
        unsave: bool,
    },
    /// Import a local `.tdesktop-theme` or `.tdesktop-palette` file into `theme.toml`.
    #[cfg(feature = "tdesktop-theme")]
    ImportTdesktopTheme(String),
    /// Export the current `theme.toml` into a `.tdesktop-theme` ZIP archive in downloads.
    #[cfg(feature = "tdesktop-theme")]
    ExportTdesktopTheme,
    /// Update a notification option.
    SetNotificationOption {
        /// Whose option.
        target: NotificationTarget,
        /// The option.
        option: NotificationOption,
        /// Its value; `None` makes a chat follow its scope.
        value: Option<bool>,
        /// The chat whose settings are shown, to load them again.
        chat_id: Option<i64>,
    },
    /// Save draft text for a chat.
    SaveDraft {
        /// Chat id.
        chat_id: i64,
        /// Forum topic.
        topic_id: Option<i32>,
        /// Draft text.
        text: String,
    },
    /// Replace the active theme sound pack (e.g. after `theme.toml` hot-reload).
    SetThemeSounds(crate::theme::sounds::Sounds),
    /// Play a custom theme sound event if configured and `theme-sounds` is enabled.
    PlaySound(crate::theme::sounds::SoundEvent),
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
    /// Sign out of Telegram and clear the local session.
    LogOut,
}

/// One step of reporting a chat or messages in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportRequest {
    /// The chat reported.
    pub chat_id: i64,
    /// The messages reported; empty to report the whole chat.
    pub message_ids: Vec<i64>,
    /// The reason picked; empty to start.
    pub option_id: String,
    /// A comment, when asked for one.
    pub text: String,
}

/// A panel that shows something Telegram has to be asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    /// Active sessions.
    Sessions,
    /// Storage use.
    Storage,
    /// Blocked people.
    Blocked,
    /// Privacy settings.
    Privacy,
    /// Notification settings.
    Notifications,
}

/// What the backend tells a frontend.
#[derive(Debug, Clone, PartialEq)]
pub enum BackendEvent {
    /// Auth prompt changed.
    AuthPrompt(AuthPrompt),
    /// Auth error message.
    AuthError(String),
    /// What the backend knows for the step it asks for next.
    AuthDetails(LoginDetails),
    /// Somebody has to sign in, though Telegram isn't reached yet; what is known until then.
    SignInNeeded(LoginDetails),
    /// Shared [`tgrs_client::store::Store`] changed; selectively refresh sidebar and/or timeline.
    StoreUpdated {
        /// Sidebar chat list changed.
        sidebar: bool,
        /// Open chat timeline changed.
        timeline: bool,
    },
    /// Status banner message (`text`, `is_error`).
    Status(String, bool),
    /// Backend connection status (connecting, reconnecting, updating, or connected).
    ConnectionState(tgrs_client::ConnectionState),
    /// The active Telegram session was logged out cleanly.
    LoggedOut,
    /// Files picked in the file dialog or pasted.
    FilesPicked(Vec<String>),
    /// This desktop has no file dialog.
    NoFileDialog,
    /// Open this chat: it was found by name, or its notification was clicked.
    OpenChat(i64),
    /// The open chat was left or deleted.
    ChatClosed(i64),
    /// No chat by that `@username`; why.
    FindFailed(String),
    /// Unread messages over all chats.
    UnreadCount(i32),
    /// Someone signed in to the account on another device.
    NewSignIn(SignInAlert),
    /// Telegram's answer to a report's step.
    ReportStepped(ReportStep),
    /// A report's step failed; why.
    ReportFailed(String),
    /// A profile was loaded into the store, or why not.
    ProfileLoaded {
        /// The chat.
        chat_id: i64,
        /// Why it couldn't be loaded.
        error: Option<String>,
    },
    /// The messages around the end of a chat, for the album there.
    AlbumLoaded {
        /// The chat.
        chat_id: i64,
        /// The messages.
        messages: Vec<MessageEntry>,
    },
    /// Every profile edit was saved.
    ProfileSaved,
    /// A profile edit was refused; the ones after it weren't sent.
    ProfileNotSaved {
        /// The field to fix.
        field: ProfileField,
        /// Why.
        message: String,
    },
    /// What a panel shows couldn't be loaded.
    PanelFailed(Panel),
    /// Search results returned.
    SearchResults(Vec<MessageEntry>),
    /// Cross-chat global search results returned.
    GlobalSearchResults(Vec<GlobalSearchHit>),
    /// Backend asks the UI to jump to and highlight a specific message (e.g. unread mention).
    JumpToMessage {
        /// Target chat id.
        chat_id: i64,
        /// Target message id.
        message_id: i64,
    },
    /// Pinned messages loaded.
    PinnedLoaded(Vec<MessageEntry>),
    /// Available emoji reactions loaded for a message.
    ReactionsLoaded {
        /// Chat id.
        chat_id: i64,
        /// Message id.
        message_id: i64,
        /// Available emoji strings.
        emojis: Vec<String>,
    },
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
    /// How many shared media of each kind a chat has.
    SharedMediaCounted {
        /// Chat id.
        chat_id: i64,
        /// Those that could be counted.
        counts: MediaCounts,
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
    /// Media/sticker file downloaded locally and ready to render.
    FileReady {
        /// TDLib file id.
        file_id: i32,
        /// Local filesystem path.
        path: PathBuf,
    },
    /// A file asked for by [`BackendCommand::EnsureFileDownloaded`] can't be had.
    FileFailed {
        /// TDLib file id.
        file_id: i32,
        /// Why.
        message: String,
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
    /// Global auto-delete & account self-destruct TTL settings loaded.
    #[cfg(feature = "timed-ttl")]
    TtlSettingsLoaded {
        /// Default auto-delete timer for new chats, in seconds.
        default_auto_delete_secs: i32,
        /// Account self-destruct inactivity period, in days.
        account_ttl_days: i32,
    },
    /// Read-receipt participants loaded for an outgoing message.
    #[cfg(feature = "timed-ttl")]
    ReadParticipantsLoaded {
        /// Chat id.
        chat_id: i64,
        /// Message id.
        message_id: i64,
        /// Users who read the message and when.
        participants: Vec<tgrs_core::model::ReadParticipant>,
    },
    /// User's Telegram contacts book loaded.
    #[cfg(feature = "contacts")]
    ContactsLoaded(Vec<tgrs_core::model::ContactRecord>),
    /// Pending scheduled messages loaded for a chat.
    #[cfg(feature = "scheduled-messages")]
    ScheduledMessagesLoaded {
        /// Chat id.
        chat_id: i64,
        /// Loaded scheduled messages.
        messages: Vec<tgrs_core::model::ScheduledMessageEntry>,
    },
    /// Answer returned by a bot callback query.
    #[cfg(feature = "bot-keyboards")]
    BotCallbackAnswered(tgrs_core::model::CallbackAnswer),
    /// Connected Telegram Login Widget web sessions loaded.
    #[cfg(feature = "extended-profile")]
    WebSessionsLoaded(Vec<tgrs_core::model::WebAuthorization>),
    /// Telegram Cloud Themes loaded.
    #[cfg(feature = "tdesktop-theme")]
    CloudThemesLoaded(Vec<tgrs_core::model::CloudTheme>),
}
