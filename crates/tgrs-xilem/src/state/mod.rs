//! Application state for `tgrs-gui`: auth, chat list, active timeline, composer,
//! preview cache, and all TUI-parity overlays.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::Arc,
};

use tgrs_app::settings::SharedSettings;
use tgrs_core::model::{
    BlockedSender, ChatFolderFilter, ChatListEntry, GlobalSearchHit, InlineQueryResponse, Media,
    MessageEntry, NotificationOption, NotificationScope, NotificationSettings, NotificationTarget,
    PrivacyRules, PrivacySetting, PrivacySettings, ProfileChange, ReplyReturnStack, SessionEntry,
    SharedMediaFilter, StickerSetEntry, StorageUsage, TdMessageSender, parse_inline_bot_query,
};
use tgrs_tdlib::{client::SendAs, store::Store};
use tgrs_xilem_ui::tokens::Theme;
use tokio::sync::mpsc::UnboundedSender;
use xilem::ImageBrush;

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
        /// Crisp vector SVG markup for the QR code.
        qr_svg: String,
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

/// Answer sent back to the shared TDLib authenticator in [`tgrs_app::bridge`].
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

/// Active overlay/drawer providing full parity with TUI popups.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ActiveOverlay {
    /// No overlay open.
    #[default]
    None,
    /// Telegram Desktop-style main hamburger menu (Find @username, Profile, Sessions, Storage, Downloads, Blocked, Privacy, Notifications, Guide).
    MainMenu,
    /// Actions for a selected message (reply, edit, delete, pin, forward, react, copy link, open/save media).
    MessageActions {
        /// Target chat id.
        chat_id: i64,
        /// Target message id.
        message_id: i64,
    },
    /// Actions for the open chat (mute, pin, archive, mark read/unread, clear history, leave/delete, block, report).
    ChatActions {
        /// Target chat id.
        chat_id: i64,
    },
    /// Choose a destination chat to forward one or more messages to.
    ForwardPicker {
        /// Source chat id.
        from_chat_id: i64,
        /// Message ids to forward.
        message_ids: Vec<i64>,
        /// Destination chat search query.
        filter: String,
        /// When true, forward as a copy without the original author header.
        send_copy: bool,
    },
    /// Pick an emoji reaction for a message.
    ReactionPicker {
        /// Chat id.
        chat_id: i64,
        /// Message id.
        message_id: i64,
        /// Available emoji reactions.
        emojis: Vec<String>,
    },
    /// Browse sticker sets and send a sticker.
    StickerPicker {
        /// Loaded sticker sets.
        sets: Vec<StickerSetEntry>,
        /// Currently opened set (with its stickers).
        active_set: Option<StickerSetEntry>,
    },
    /// Ask whether to send selected images as compressed photos or original files, with optional caption.
    SendAsPrompt {
        /// File paths queued to send.
        paths: Vec<String>,
        /// Optional caption text.
        caption: String,
    },
    /// In-chat message search.
    SearchMessages {
        /// Search query.
        query: String,
        /// Matching messages.
        results: Vec<MessageEntry>,
    },
    /// Cross-chat global message search.
    GlobalSearch {
        /// Search query.
        query: String,
        /// Matching cross-chat hits.
        results: Vec<GlobalSearchHit>,
    },
    /// Pinned messages in the open chat.
    PinnedMessages {
        /// Pinned messages snapshot.
        messages: Vec<MessageEntry>,
    },
    /// Forum topics in a forum supergroup.
    Topics,
    /// Profile inspector for the open chat / user.
    Profile {
        /// Chat id whose profile is shown.
        chat_id: i64,
    },
    /// Edit current user's profile (first name, last name, bio, username).
    EditProfile {
        /// First name input.
        first_name: String,
        /// Last name input.
        last_name: String,
        /// Bio input.
        bio: String,
        /// Username input.
        username: String,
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
    /// Privacy settings editor.
    PrivacySettings {
        /// Loaded privacy settings.
        settings: Option<PrivacySettings>,
    },
    /// Notification settings editor (global scopes + current chat).
    NotificationSettings {
        /// Loaded notification settings.
        settings: Option<NotificationSettings>,
    },
    /// Report a chat or message.
    Report {
        /// Chat id to report.
        chat_id: i64,
        /// Optional specific message id.
        message_id: Option<i64>,
        /// Optional report comment.
        comment: String,
    },
    /// Find a public chat or username (`@username`).
    FindChat {
        /// Username query.
        query: String,
    },
    /// Command & shortcuts reference guide.
    CommandGuide,
}

/// Commands dispatched from Xilem UI callbacks to the Tokio TDLib backend.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum GuiCommand {
    /// Answer the current interactive auth prompt.
    Auth(AuthAnswer),
    /// Open a chat and load its history/topics/pins.
    OpenChat(i64),
    /// Load older history in the open chat.
    LoadMoreHistory,
    /// Select a forum topic (`None` for all messages).
    SelectTopic(Option<i32>),
    /// Send a new message or save an edited message.
    SendMessage {
        /// Text content.
        text: String,
        /// Optional reply target message id.
        reply_to: Option<i64>,
        /// Optional message id being edited.
        edit_id: Option<i64>,
        /// Send silently without notification sound.
        silent: bool,
    },
    /// Delete one or more messages (optionally for everyone).
    DeleteMessages {
        /// Chat id.
        chat_id: i64,
        /// Message ids.
        message_ids: Vec<i64>,
        /// Delete for all participants.
        revoke: bool,
    },
    /// Pin or unpin a message.
    PinMessage {
        /// Chat id.
        chat_id: i64,
        /// Message id.
        message_id: i64,
        /// True to pin, false to unpin.
        pin: bool,
    },
    /// Forward one or more messages to another chat.
    ForwardMessages {
        /// Source chat id.
        from_chat_id: i64,
        /// Message ids.
        message_ids: Vec<i64>,
        /// Destination chat id.
        to_chat_id: i64,
        /// When true, forward without the original author header.
        send_copy: bool,
    },
    /// Copy arbitrary text to the system clipboard.
    CopyText(String),
    /// Fetch available emoji reactions for a message.
    LoadReactions {
        /// Chat id.
        chat_id: i64,
        /// Message id.
        message_id: i64,
    },
    /// Toggle an emoji reaction on a message.
    SetReaction {
        /// Chat id.
        chat_id: i64,
        /// Message id.
        message_id: i64,
        /// Emoji string.
        emoji: String,
    },
    /// Copy a message's Telegram link to the clipboard.
    CopyMessageLink {
        /// Chat id.
        chat_id: i64,
        /// Message id.
        message_id: i64,
    },
    /// Open file chooser portal (`ashpd`) to pick files to send.
    PickFiles,
    /// Paste files or image from clipboard.
    PasteAttachment,
    /// Send picked files as photos or documents, with optional caption.
    SendFiles {
        /// File paths.
        paths: Vec<String>,
        /// Photo vs document mode.
        send_as: SendAs,
        /// Optional caption text.
        caption: String,
    },
    /// Open a message's media via `ashpd` OpenURI portal.
    OpenMedia(i64),
    /// Open an arbitrary [`Media`] item via `ashpd` OpenURI portal.
    OpenMediaItem(Media),
    /// Load shared media for a chat.
    LoadSharedMedia {
        /// Target chat id.
        chat_id: i64,
        /// Media category filter.
        filter: SharedMediaFilter,
        /// Pagination cursor (`0` for first page).
        from_message_id: i64,
    },
    /// Save a message's media to `download_dir`.
    SaveMedia(i64),
    /// Open a URL via `ashpd` OpenURI portal.
    OpenUrl(String),
    /// Decode a local preview file into an `ImageBrush`.
    DecodePreview {
        /// TDLib file id.
        file_id: i32,
        /// Local path (empty if download needed first).
        path: String,
    },
    /// Search messages inside the open chat.
    SearchMessages(String),
    /// Search messages globally across all chats.
    SearchGlobalMessages(String),
    /// Find and jump to the next unread `@mention` or reply in a chat.
    JumpNextUnreadMention(i64),
    /// Load pinned messages for a chat.
    LoadPinnedMessages(i64),
    /// Load forum topics for a chat.
    LoadTopics(i64),
    /// Load sticker sets.
    LoadStickerSets,
    /// Load stickers in a specific set.
    LoadStickerSet(i64),
    /// Send a sticker.
    SendSticker {
        /// Target chat id.
        chat_id: i64,
        /// Sticker entry.
        sticker: tgrs_core::model::StickerEntry,
    },
    /// Chat actions.
    SetChatMuted(i64, bool),
    /// Pin/unpin chat.
    SetChatPinned(i64, bool),
    /// Reorder a pinned chat one step up or down.
    MovePinnedChat {
        /// Chat id to move.
        chat_id: i64,
        /// True to move up, false to move down.
        up: bool,
    },
    /// Archive/unarchive chat.
    SetChatArchived(i64, bool),
    /// Mark chat read/unread.
    SetChatRead(i64, bool),
    /// Clear chat history.
    ClearChatHistory(i64),
    /// Leave chat.
    LeaveChat(i64),
    /// Delete chat.
    DeleteChat(i64),
    /// Block/unblock chat.
    SetChatBlocked(i64, bool),
    /// Resolve public `@username` and open it.
    FindPublicChat(String),
    /// Load profile info for a chat.
    LoadProfile(i64),
    /// Save profile changes.
    ChangeProfile(ProfileChange),
    /// Load active sessions.
    LoadSessions,
    /// Confirm an unconfirmed session.
    ConfirmSession(i64),
    /// Terminate one session.
    TerminateSession(i64),
    /// Terminate all other sessions.
    TerminateOtherSessions,
    /// Load storage usage.
    LoadStorage,
    /// Clear cached files (all or one chat).
    ClearCache(Option<i64>),
    /// Pause an active download.
    PauseDownload(i32),
    /// Cancel an active download.
    CancelDownload(i32),
    /// Clear completed downloads from list.
    ClearFinishedDownloads,
    /// Load blocked senders.
    LoadBlocked,
    /// Unblock a sender.
    UnblockSender(BlockedSender),
    /// Load privacy settings.
    LoadPrivacy,
    /// Toggle read date visibility.
    SetShowReadDate(bool),
    /// Cycle a privacy setting rule.
    SetPrivacyRules(PrivacySetting, PrivacyRules),
    /// Load notification settings.
    LoadNotificationSettings(Option<i64>),
    /// Update a notification option.
    SetNotificationOption(NotificationTarget, NotificationOption, bool),
    /// Report a chat or message.
    ReportChat {
        /// Chat id.
        chat_id: i64,
        /// Message ids (empty for chat report).
        message_ids: Vec<i64>,
        /// Reason text.
        reason: String,
    },
    /// Save draft text for a chat.
    SaveDraft {
        /// Chat id.
        chat_id: i64,
        /// Draft text.
        text: String,
    },
    /// Query an inline bot (e.g. `@gif cat`, `@pic sunset`).
    QueryInlineBot {
        /// Active chat id.
        chat_id: i64,
        /// Bot username without `@`.
        bot_username: String,
        /// Query string after `@bot `.
        query: String,
        /// Pagination offset (`""` for first page).
        offset: String,
    },
    /// Decode an inline base64 JPEG minithumbnail immediately (zero network wait).
    DecodeMinithumbnail {
        /// Message id owning the minithumbnail.
        message_id: i64,
        /// Base64-encoded JPEG bytes from TDLib.
        base64_jpeg: String,
    },
    /// Send a chosen inline bot result into the open chat.
    SendInlineResult {
        /// Active chat id.
        chat_id: i64,
        /// Inline query id from `InlineQueryResponse`.
        query_id: i64,
        /// Result id from `InlineBotResult`.
        result_id: String,
        /// Optional reply-to message id.
        reply_to: Option<i64>,
        /// Send silently.
        silent: bool,
    },
}

/// Events sent from the Tokio backend back to the Xilem UI thread.
#[derive(Debug)]
#[cfg_attr(not(feature = "media-preview"), allow(dead_code))]
pub enum GuiEvent {
    /// Auth prompt changed.
    AuthPrompt(AuthPrompt),
    /// Auth error message from TDLib.
    AuthError(String),
    /// The shared `Store` changed; selectively refresh sidebar and/or timeline.
    StoreUpdated {
        /// Sidebar chat list changed.
        sidebar: bool,
        /// Open chat timeline changed.
        timeline: bool,
    },
    /// Status banner message (`text`, `is_error`).
    Status(String, bool),
    /// Files picked (trigger Send-As prompt if images are present).
    FilesPicked(Vec<String>),
    /// Search results returned.
    SearchResults(Vec<MessageEntry>),
    /// Cross-chat global search results returned.
    GlobalSearchResults(Vec<GlobalSearchHit>),
    /// Backend asks the UI to jump to and highlight a specific message.
    JumpToMessage {
        /// Target chat id.
        chat_id: i64,
        /// Target message id.
        message_id: i64,
    },
    /// Pinned messages loaded.
    PinnedLoaded(Vec<MessageEntry>),
    /// Shared media loaded for the Profile / Chat Info browser.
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
    /// Available reactions loaded for a message.
    ReactionsLoaded {
        /// Chat id.
        chat_id: i64,
        /// Message id.
        message_id: i64,
        /// Emojis.
        emojis: Vec<String>,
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
    /// Inline media preview decoded (single frame or animated frames).
    PreviewDecoded {
        /// TDLib file id.
        file_id: i32,
        /// Ready-to-render Xilem image frames (1 frame for static, >1 for animated GIF/WebP).
        frames: Vec<ImageBrush>,
    },
    /// Instant minithumbnail decoded for a message.
    MinithumbnailDecoded {
        /// Message id.
        message_id: i64,
        /// Ready-to-render Xilem image brush.
        brush: ImageBrush,
    },
    /// Advances animated GIF/WebP frame counter when animations are active.
    AnimationTick,
    /// Inline bot query results loaded (`@gif`, `@pic`, etc.).
    InlineResultsLoaded(InlineQueryResponse),
    /// Inline bot query failed.
    InlineQueryFailed {
        /// Bot username without `@`.
        bot_username: String,
        /// Query that failed.
        query: String,
        /// Error message from TDLib.
        message: String,
    },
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

/// One entry in the bottom-to-top virtualized timeline (`index 0` = newest item at bottom).
#[derive(Debug, Clone)]
pub enum TimelineRow {
    /// A message entry at `msg_index` inside `AppState::cached_messages`.
    Message {
        /// Index into `AppState::cached_messages`.
        msg_index: usize,
        /// True when continuing a consecutive group from the same sender within 10 minutes.
        is_grouped: bool,
        /// True when this is the final message of a consecutive sender group.
        is_last_in_group: bool,
    },
    /// A per-day date separator pill (`Today`, `Yesterday`, `Dec 15`).
    DateDivider(String),
    /// Unread messages divider bar (`N unread messages`).
    UnreadDivider(usize),
}

/// Top-level Xilem application state for `tgrs-gui`.
pub struct AppState {
    /// Shared resolved settings (`config.toml`).
    pub settings: SharedSettings,
    /// Derived GUI design tokens.
    pub theme: Theme,
    /// Shared TDLib in-memory store.
    pub store: Arc<Store>,
    /// Channel to send commands to the Tokio backend.
    pub cmd_tx: UnboundedSender<GuiCommand>,
    /// Current authentication stage.
    pub auth: AuthPrompt,
    /// Primary auth input field (phone, code, password, email, or first name).
    pub auth_input: String,
    /// Secondary auth input field (last name during registration).
    pub auth_input_secondary: String,
    /// Last auth error message.
    pub auth_error: Option<String>,
    /// Parsed SVG tree for the active QR login code (parsed once per token refresh).
    pub qr_tree: Option<Arc<tgrs_xilem_ui::icons::QrTree>>,
    /// Sidebar chat filter query.
    pub chat_filter: String,
    /// Active Telegram Desktop sidebar folder filter tab.
    pub active_folder: ChatFolderFilter,
    /// Cached filtered sidebar chats for O(1) `VirtualScroll` access.
    pub cached_chats: Vec<ChatListEntry>,
    /// Cached ordered messages for the open chat (oldest -> newest).
    pub cached_messages: Vec<MessageEntry>,
    /// Precomputed message id -> index lookup for fast reply-quote resolution.
    pub cached_message_index: HashMap<i64, usize>,
    /// Precomputed bottom-to-top timeline rows (`index 0` = newest at bottom).
    pub timeline_rows: Vec<TimelineRow>,
    /// Optional target row index to snap the bottom-to-top `VirtualScroll` to (`0` = bottom).
    pub timeline_jump_to: Option<usize>,
    /// Multi-selected message ids in the open chat.
    pub selected_messages: HashSet<i64>,
    /// Message temporarily highlighted after jumping from a reply quote, search, or pin.
    pub highlighted_message_id: Option<i64>,
    /// Active cursor when cycling the `44px` Pinned Message Strip.
    pub pinned_index: usize,
    /// Stack of message IDs to return to after jumping to replied-to messages (`tdesktop` `_replyReturns`).
    pub reply_returns: ReplyReturnStack,
    /// Deferred cross-chat jump target `(chat_id, message_id)` resolved once history loads.
    pub pending_jump: Option<(i64, i64)>,
    /// Composer text input.
    pub composer_text: String,
    /// Message being replied to `(message_id, preview_text)`.
    pub reply_to: Option<(i64, String)>,
    /// Message being edited `message_id`.
    pub editing_message_id: Option<i64>,
    /// Send next message silently.
    pub send_silent: bool,
    /// Active `@bot query` inline bot popup state above the composer.
    pub inline_query: Option<InlineQueryState>,
    /// Currently open modal/drawer overlay.
    pub overlay: ActiveOverlay,
    /// Status bar message `(text, is_error)`.
    pub status: Option<(String, bool)>,
    /// Decoded inline media previews keyed by TDLib `file_id` (static or multi-frame animated).
    pub previews: HashMap<i32, Vec<ImageBrush>>,
    /// Instant minithumbnail brushes keyed by `message_id`.
    pub minithumbnails: HashMap<i64, ImageBrush>,
    /// Insertion order for bounded FIFO preview eviction.
    pub preview_order: VecDeque<i32>,
    /// File ids already requested for preview decoding.
    pub preview_requested: HashSet<i32>,
    /// Message ids whose minithumbnails were already requested.
    pub minithumb_requested: HashSet<i64>,
    /// Animation tick counter for cycling multi-frame GIF/WebP previews.
    pub anim_tick: usize,
    /// Monotonic counter bumped when sidebar data changes.
    pub sidebar_revision: u64,
    /// Monotonic counter bumped when timeline data changes.
    pub timeline_revision: u64,
    /// Monotonic counter bumped when an inline preview image finishes decoding.
    pub preview_revision: u64,
    /// Active Shared Media tab in the Profile drawer.
    pub shared_media_tab: SharedMediaFilter,
    /// Loaded items for the active Shared Media tab.
    pub shared_media_items: Vec<MessageEntry>,
    /// True while Shared Media items are loading.
    pub shared_media_loading: bool,
    /// Receiver handed once to the Xilem `task` view that runs the backend.
    pub backend_rx: Option<tokio::sync::mpsc::UnboundedReceiver<GuiCommand>>,
    /// Run offline demo backend instead of TDLib.
    pub demo: bool,
}

impl AppState {
    /// Creates initial GUI state before launching the Xilem event loop.
    pub fn new(settings: SharedSettings, demo: bool) -> Self {
        let font_family: &'static str = match settings.gui.font_family.trim() {
            "" | "sans-serif" => "sans-serif",
            "system-ui" => "system-ui",
            "serif" => "serif",
            "monospace" => "monospace",
            custom => Box::leak(custom.to_owned().into_boxed_str()),
        };
        let theme = Theme::new(
            settings.gui.font_size,
            settings.gui.compact_mode,
            settings.gui.show_avatars,
            settings.gui.inline_media_max_width,
        )
        .with_font_family(font_family);
        let (cmd_tx, backend_rx) = tokio::sync::mpsc::unbounded_channel();
        Self {
            settings,
            theme,
            store: Arc::new(Store::default()),
            cmd_tx,
            auth: AuthPrompt::Connecting,
            auth_input: String::new(),
            auth_input_secondary: String::new(),
            auth_error: None,
            qr_tree: None,
            chat_filter: String::new(),
            active_folder: ChatFolderFilter::All,
            cached_chats: Vec::new(),
            cached_messages: Vec::new(),
            cached_message_index: HashMap::new(),
            timeline_rows: Vec::new(),
            timeline_jump_to: None,
            selected_messages: HashSet::new(),
            highlighted_message_id: None,
            pinned_index: 0,
            reply_returns: ReplyReturnStack::default(),
            pending_jump: None,
            composer_text: String::new(),
            reply_to: None,
            editing_message_id: None,
            send_silent: false,
            inline_query: None,
            overlay: ActiveOverlay::None,
            status: None,
            previews: HashMap::new(),
            minithumbnails: HashMap::new(),
            preview_order: VecDeque::new(),
            preview_requested: HashSet::new(),
            minithumb_requested: HashSet::new(),
            anim_tick: 0,
            sidebar_revision: 0,
            timeline_revision: 0,
            preview_revision: 0,
            shared_media_tab: SharedMediaFilter::Photos,
            shared_media_items: Vec::new(),
            shared_media_loading: false,
            backend_rx: Some(backend_rx),
            demo,
        }
    }

    /// Sends a command to the Tokio backend.
    pub fn send(&self, cmd: GuiCommand) {
        let _ = self.cmd_tx.send(cmd);
    }

    /// Updates composer text and triggers/clears `@bot query` inline bot lookups.
    pub fn set_composer_text(&mut self, value: String) {
        self.composer_text = value;
        let chat_id = self.store.open_chat_id_i64();
        if chat_id == 0 {
            self.inline_query = None;
            return;
        }
        let Some((bot, query)) = parse_inline_bot_query(&self.composer_text) else {
            self.inline_query = None;
            return;
        };
        let unchanged = self
            .inline_query
            .as_ref()
            .is_some_and(|iq| iq.bot_username.eq_ignore_ascii_case(bot) && iq.query == query);
        if unchanged {
            return;
        }
        let bot_username = bot.to_owned();
        let query_owned = query.to_owned();
        let prev_response = self
            .inline_query
            .as_ref()
            .filter(|iq| iq.bot_username.eq_ignore_ascii_case(&bot_username))
            .and_then(|iq| iq.response.clone());
        self.inline_query = Some(InlineQueryState {
            bot_username: bot_username.clone(),
            query: query_owned.clone(),
            loading: true,
            response: prev_response,
            error: None,
        });
        self.send(GuiCommand::QueryInlineBot {
            chat_id,
            bot_username,
            query: query_owned,
            offset: String::new(),
        });
    }

    /// Refreshes the cached filtered sidebar chat list from `Store`.
    pub fn refresh_sidebar_cache(&mut self) {
        let filter = self.chat_filter.trim().to_ascii_lowercase();
        let chats = if self.active_folder == ChatFolderFilter::Archived {
            self.store.archived_chat_list()
        } else {
            self.store
                .chat_list()
                .into_iter()
                .filter(|c| self.active_folder.matches(c))
                .collect()
        };
        self.cached_chats = if filter.is_empty() {
            chats
        } else {
            chats
                .into_iter()
                .filter(|c| c.chat_name.to_ascii_lowercase().contains(&filter))
                .collect()
        };
        self.sidebar_revision = self.sidebar_revision.wrapping_add(1);
    }

    /// Scrolls the timeline to `msg_id` (if loaded) and highlights it.
    pub fn jump_to_message(&mut self, msg_id: i64) {
        if let Some(&msg_idx) = self.cached_message_index.get(&msg_id)
            && let Some(row_idx) = self.timeline_rows.iter().position(|r| {
                matches!(
                    r,
                    TimelineRow::Message { msg_index, .. } if *msg_index == msg_idx
                )
            })
        {
            self.highlighted_message_id = Some(msg_id);
            self.timeline_jump_to = Some(row_idx);
        } else {
            self.status = Some((
                format!("Message #{msg_id} is not loaded yet — scroll up to load older history"),
                false,
            ));
        }
    }

    /// Jumps to `msg_id`, recording `from_id` on the reply-return stack so clicking
    /// `↩` returns to where the user jumped from.
    pub fn jump_to_message_from(&mut self, msg_id: i64, from_id: Option<i64>) {
        if let Some(origin) = from_id {
            self.reply_returns.push(origin);
        }
        self.jump_to_message(msg_id);
    }

    /// Pops the reply-return stack to jump back, or jumps to the bottom (`0`) if empty.
    pub fn scroll_down_or_return(&mut self) {
        if let Some(return_id) = self.reply_returns.pop() {
            self.jump_to_message(return_id);
            return;
        }
        self.highlighted_message_id = None;
        self.timeline_jump_to = Some(0);
    }

    /// Formats all multi-selected messages and copies them to the system clipboard.
    pub fn copy_selected_messages(&mut self) {
        if self.selected_messages.is_empty() {
            return;
        }
        let mut selected: Vec<&MessageEntry> = self
            .cached_messages
            .iter()
            .filter(|m| self.selected_messages.contains(&m.id()))
            .collect();
        selected.sort_by_key(|m| m.id());
        let formatted = if selected.len() == 1 {
            selected[0].message_content_to_string()
        } else {
            selected
                .iter()
                .map(|m| {
                    let author = self
                        .store
                        .sender_name(m.sender())
                        .unwrap_or_else(|| "Unknown".to_owned());
                    format!("{author}: {}", m.message_content_to_string())
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        let count = selected.len();
        self.send(GuiCommand::CopyText(formatted));
        self.selected_messages.clear();
        self.status = Some((
            if count == 1 {
                "Copied message".to_owned()
            } else {
                format!("Copied {count} messages")
            },
            false,
        ));
    }

    /// Refreshes the cached timeline messages & precomputed bottom-to-top rows from `Store`.
    pub fn refresh_timeline_cache(&mut self) {
        let prev_len = self.cached_messages.len();
        let messages = self.store.ordered_messages_snapshot();
        self.cached_message_index.clear();
        self.cached_message_index.reserve(messages.len());
        for (idx, m) in messages.iter().enumerate() {
            self.cached_message_index.insert(m.id(), idx);
        }

        // Build chronological rows (oldest -> newest) with per-day date pills and author grouping,
        // then reverse so index 0 is the newest message at the bottom of `VirtualScroll::BottomToTop`.
        let mut chrono_rows = Vec::with_capacity(messages.len() + 8);
        let mut prev_day: Option<String> = None;
        let mut prev_sender: Option<TdMessageSender> = None;
        let mut prev_ts: Option<i32> = None;
        let today = local_day_label(jiff::Timestamp::now().as_second() as i32);
        let me_id = self.store.me();
        let last_read_inbox = self.store.open_chat_last_read_inbox();
        let unread_incoming_total = if last_read_inbox > 0 {
            messages
                .iter()
                .filter(|m| {
                    m.id() > last_read_inbox
                        && !matches!(m.sender(), TdMessageSender::User(uid) if uid == me_id)
                })
                .count()
        } else {
            0
        };
        let mut unread_divider_inserted = false;

        for (idx, m) in messages.iter().enumerate() {
            let day = local_day_label(m.timestamp());
            let new_day = prev_day.as_deref() != Some(day.as_str());
            if new_day {
                let label = if day == today {
                    "Today".to_owned()
                } else {
                    day.clone()
                };
                chrono_rows.push(TimelineRow::DateDivider(label));
                prev_day = Some(day.clone());
            }
            let sender = m.sender();
            let is_outgoing = matches!(sender, TdMessageSender::User(uid) if uid == me_id);
            if !unread_divider_inserted
                && unread_incoming_total > 0
                && !is_outgoing
                && m.id() > last_read_inbox
            {
                chrono_rows.push(TimelineRow::UnreadDivider(unread_incoming_total));
                unread_divider_inserted = true;
            }
            let is_grouped = !new_day
                && prev_sender == Some(sender)
                && prev_ts.is_some_and(|t| (m.timestamp() - t).abs() <= 600);
            let is_last_in_group = messages.get(idx + 1).is_none_or(|next| {
                next.sender() != sender
                    || (next.timestamp() - m.timestamp()).abs() > 600
                    || local_day_label(next.timestamp()) != day
            });
            chrono_rows.push(TimelineRow::Message {
                msg_index: idx,
                is_grouped,
                is_last_in_group,
            });
            prev_sender = Some(sender);
            prev_ts = Some(m.timestamp());
        }
        chrono_rows.reverse();

        self.cached_messages = messages;
        self.timeline_rows = chrono_rows;
        if prev_len == 0 && !self.cached_messages.is_empty() {
            self.timeline_jump_to = Some(0);
        }
        self.timeline_revision = self.timeline_revision.wrapping_add(1);
    }

    /// Returns the active preview brush for `file_id` (cycling frames if animated).
    pub fn preview_brush(&self, file_id: i32) -> Option<ImageBrush> {
        let frames = self.previews.get(&file_id)?;
        if frames.is_empty() {
            None
        } else {
            Some(frames[self.anim_tick % frames.len()].clone())
        }
    }

    /// Applies an incoming [`GuiEvent`] on the Xilem UI thread.
    pub fn handle_event(&mut self, event: GuiEvent) {
        match event {
            GuiEvent::AuthPrompt(prompt) => {
                self.qr_tree = match &prompt {
                    AuthPrompt::QrCode { qr_svg, .. } => {
                        tgrs_xilem_ui::icons::parse_svg_tree(qr_svg)
                    }
                    _ => None,
                };
                self.auth = prompt;
                self.auth_input.clear();
                self.auth_input_secondary.clear();
                self.auth_error = None;
            }
            GuiEvent::AuthError(msg) => {
                self.auth_error = Some(msg);
            }
            GuiEvent::StoreUpdated { sidebar, timeline } => {
                if sidebar {
                    self.refresh_sidebar_cache();
                }
                if timeline {
                    self.refresh_timeline_cache();
                    if let Some((target_cid, target_mid)) = self.pending_jump
                        && target_cid == self.store.open_chat_id_i64()
                        && self.cached_message_index.contains_key(&target_mid)
                    {
                        self.pending_jump = None;
                        self.jump_to_message(target_mid);
                    }
                    self.request_missing_previews();
                }
            }
            GuiEvent::Status(msg, is_error) => {
                self.status = Some((msg, is_error));
            }
            GuiEvent::FilesPicked(paths) => {
                if !paths.is_empty() {
                    self.overlay = ActiveOverlay::SendAsPrompt {
                        paths,
                        caption: String::new(),
                    };
                }
            }
            GuiEvent::SearchResults(results) => {
                if let ActiveOverlay::SearchMessages {
                    results: ref mut r, ..
                } = self.overlay
                {
                    *r = results;
                }
            }
            GuiEvent::GlobalSearchResults(results) => {
                if let ActiveOverlay::GlobalSearch {
                    results: ref mut r, ..
                } = self.overlay
                {
                    *r = results;
                }
            }
            GuiEvent::JumpToMessage {
                chat_id,
                message_id,
            } => {
                if chat_id == self.store.open_chat_id_i64() {
                    self.jump_to_message(message_id);
                } else {
                    self.pending_jump = Some((chat_id, message_id));
                    self.send(GuiCommand::OpenChat(chat_id));
                }
            }
            GuiEvent::PinnedLoaded(messages) => {
                self.overlay = ActiveOverlay::PinnedMessages { messages };
            }
            GuiEvent::SharedMediaLoaded {
                chat_id,
                filter,
                items,
                append,
            } => {
                if matches!(self.overlay, ActiveOverlay::Profile { chat_id: open } if open == chat_id)
                {
                    self.shared_media_tab = filter;
                    self.shared_media_loading = false;
                    if append {
                        self.shared_media_items.extend(items);
                    } else {
                        self.shared_media_items = items;
                    }
                }
            }
            GuiEvent::ReactionsLoaded {
                chat_id,
                message_id,
                emojis,
            } => {
                self.overlay = ActiveOverlay::ReactionPicker {
                    chat_id,
                    message_id,
                    emojis,
                };
            }
            GuiEvent::StickerSetsLoaded(sets) => {
                self.overlay = ActiveOverlay::StickerPicker {
                    sets,
                    active_set: None,
                };
            }
            GuiEvent::StickerSetLoaded(set) => {
                // Request thumbnail decoding for stickers in the opened set.
                for sticker in &set.stickers {
                    if let Some(ref p) = sticker.preview
                        && !self.previews.contains_key(&p.id)
                        && !self.preview_requested.contains(&p.id)
                    {
                        self.preview_requested.insert(p.id);
                        self.send(GuiCommand::DecodePreview {
                            file_id: p.id,
                            path: p.local_path.clone(),
                        });
                    }
                }
                if let ActiveOverlay::StickerPicker {
                    ref mut active_set, ..
                } = self.overlay
                {
                    *active_set = Some(set);
                }
            }
            GuiEvent::SessionsLoaded(sessions) => {
                self.overlay = ActiveOverlay::Sessions { sessions };
            }
            GuiEvent::StorageLoaded(usage) => {
                self.overlay = ActiveOverlay::Storage { usage: Some(usage) };
            }
            GuiEvent::BlockedLoaded(blocked) => {
                self.overlay = ActiveOverlay::BlockedList { blocked };
            }
            GuiEvent::PrivacyLoaded(settings) => {
                self.overlay = ActiveOverlay::PrivacySettings {
                    settings: Some(settings),
                };
            }
            GuiEvent::NotificationSettingsLoaded(settings) => {
                self.overlay = ActiveOverlay::NotificationSettings {
                    settings: Some(settings),
                };
            }
            GuiEvent::PreviewDecoded { file_id, frames } => {
                // Keep preview cache bounded with deterministic FIFO eviction.
                let max_previews = if self.settings.app.low_memory { 12 } else { 32 };
                if !self.previews.contains_key(&file_id) {
                    while self.previews.len() >= max_previews {
                        if let Some(oldest) = self.preview_order.pop_front() {
                            self.previews.remove(&oldest);
                            self.preview_requested.remove(&oldest);
                        } else {
                            break;
                        }
                    }
                    self.preview_order.push_back(file_id);
                }
                self.previews.insert(file_id, frames);
                self.preview_revision = self.preview_revision.wrapping_add(1);
            }
            GuiEvent::MinithumbnailDecoded { message_id, brush } => {
                if self.minithumbnails.len() >= 48 {
                    self.minithumbnails.clear();
                    self.minithumb_requested.clear();
                }
                self.minithumbnails.insert(message_id, brush);
                self.preview_revision = self.preview_revision.wrapping_add(1);
            }
            GuiEvent::AnimationTick => {
                if self.previews.values().any(|f| f.len() > 1) {
                    self.anim_tick = self.anim_tick.wrapping_add(1);
                }
            }
            GuiEvent::InlineResultsLoaded(response) => {
                if let Some(iq) = self.inline_query.as_mut()
                    && iq.bot_username.eq_ignore_ascii_case(&response.bot_username)
                    && iq.query == response.query
                {
                    iq.loading = false;
                    iq.error = None;
                    iq.response = Some(response);
                }
            }
            GuiEvent::InlineQueryFailed {
                bot_username,
                query,
                message,
            } => {
                if let Some(iq) = self.inline_query.as_mut()
                    && iq.bot_username.eq_ignore_ascii_case(&bot_username)
                    && iq.query == query
                {
                    iq.loading = false;
                    iq.error = Some(message);
                }
            }
        }
    }

    /// Releases decoded preview and minithumbnail RGBA buffers when switching chats.
    pub fn clear_chat_previews(&mut self) {
        self.previews.clear();
        self.previews.shrink_to_fit();
        self.preview_order.clear();
        self.preview_order.shrink_to_fit();
        self.preview_requested.clear();
        self.preview_requested.shrink_to_fit();
        self.minithumbnails.clear();
        self.minithumbnails.shrink_to_fit();
        self.minithumb_requested.clear();
        self.minithumb_requested.shrink_to_fit();
    }

    /// Requests inline preview decoding for recently visible messages in the open chat.
    fn request_missing_previews(&mut self) {
        if !self.settings.media.auto_download_previews {
            return;
        }
        let window = if self.settings.app.low_memory { 12 } else { 24 };
        let start = self.cached_messages.len().saturating_sub(window);
        let mut to_decode = Vec::new();
        let mut to_mini = Vec::new();
        for msg in &self.cached_messages[start..] {
            let Some(media) = msg.media() else {
                continue;
            };
            if let Some(preview) = media.inline_preview()
                && !self.previews.contains_key(&preview.id)
                && !self.preview_requested.contains(&preview.id)
                && (preview.downloaded_path().is_some()
                    || self.settings.media.auto_downloads(preview.size))
            {
                self.preview_requested.insert(preview.id);
                to_decode.push((preview.id, preview.local_path.clone()));
            }
            if let Some(ref b64) = media.minithumbnail
                && !self.minithumbnails.contains_key(&msg.id())
                && !self.minithumb_requested.contains(&msg.id())
            {
                self.minithumb_requested.insert(msg.id());
                to_mini.push((msg.id(), b64.clone()));
            }
        }
        for (file_id, path) in to_decode {
            self.send(GuiCommand::DecodePreview { file_id, path });
        }
        for (message_id, base64_jpeg) in to_mini {
            self.send(GuiCommand::DecodeMinithumbnail {
                message_id,
                base64_jpeg,
            });
        }
    }
}

fn local_day_label(unix_secs: i32) -> String {
    tgrs_core::model::local_time(unix_secs)
        .strftime("%b %d")
        .to_string()
}

/// Helper to build a default notification scope list for the notification settings UI.
pub const NOTIFICATION_SCOPES: [NotificationScope; 3] = [
    NotificationScope::PrivateChats,
    NotificationScope::Groups,
    NotificationScope::Channels,
];
