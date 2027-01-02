//! The drawer, dialog or menu shown over the main view; one at a time. Each frontend draws
//! them its own way (a side drawer, a cursor menu, a terminal popup); the state is shared.

use tgrs_core::model::{
    BlockedSender, GlobalSearchHit, MediaCounts, MessageEntry, NotificationSettings,
    PrivacySettings, ProfileEdit, ProfileField, ReportOption, ReportStep, SessionEntry,
    SharedMediaFilter, SponsoredMessage, StorageUsage,
};
use tgrs_i18n::t;

/// Where a report stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportStage {
    /// Waiting for Telegram.
    Sending,
    /// Pick one of the reasons.
    Choose {
        /// The question.
        title: String,
        /// The reasons.
        options: Vec<ReportOption>,
    },
    /// Write a comment.
    Write {
        /// The reason picked.
        option_id: String,
        /// The comment may be empty.
        optional: bool,
    },
    /// The report can't go on; why.
    Failed(String),
}

/// Told when Telegram wants messages along with a chat report.
pub fn report_needs_messages() -> &'static str {
    t!("overlay-report-messages-only")
}

impl ReportStage {
    /// What Telegram's answer leads to; `None` once the report is sent.
    pub fn after(step: ReportStep) -> Option<Self> {
        Some(match step {
            ReportStep::Done => return None,
            ReportStep::ChooseOption { title, options } => Self::Choose { title, options },
            ReportStep::WriteText {
                option_id,
                optional,
            } => Self::Write {
                option_id,
                optional,
            },
            ReportStep::NeedsMessages => Self::Failed(report_needs_messages().to_owned()),
        })
    }
}

/// Where looking a chat up by name stands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Lookup {
    /// Not asked yet.
    #[default]
    Typing,
    /// Waiting for Telegram.
    Searching,
    /// Not found; why.
    Failed(String),
}

/// How far a search for messages is.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Search<T> {
    /// The text is being typed.
    #[default]
    Typing,
    /// Waiting for Telegram.
    Searching,
    /// What matched.
    Found(Vec<T>),
}

/// A categorized Settings page inside [`Overlay::Settings`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsPage {
    /// Top-level Settings hub (Edit Profile, Notifications, Privacy & Security, Advanced, Shortcuts).
    Root,
    /// Privacy rules, blocked users, and active sessions.
    PrivacyAndSecurity,
    /// Storage & cache and downloads.
    Advanced,
    /// What there is to set before anybody has signed in.
    SignedOut,
}

/// What is shown over the main view.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Overlay {
    /// Nothing.
    #[default]
    None,
    /// The main menu.
    MainMenu,
    /// Categorized Settings pages.
    Settings(SettingsPage),
    /// Pick the chat to forward messages to.
    ForwardPicker {
        /// The chat the messages are in.
        from_chat_id: i64,
        /// The messages.
        message_ids: Vec<i64>,
        /// The search text over the chats.
        filter: String,
        /// Forward as a copy, without the original author.
        send_copy: bool,
        /// Drop captions from forwarded media messages.
        drop_captions: bool,
        /// Optional comment captured from the composer when opening the picker.
        comment: String,
        /// Whether to send `comment` alongside the forwarded messages.
        include_comment: bool,
    },
    /// Confirm pinning a message with silent / private-only options.
    PinConfirm {
        /// The chat containing the message.
        chat_id: i64,
        /// The message to pin.
        message_id: i64,
        /// Pin without notifying chat members.
        silent: bool,
        /// Pin only for yourself in private chats.
        only_for_self: bool,
    },
    /// Pick a reaction for a message.
    ReactionPicker {
        /// The chat.
        chat_id: i64,
        /// The message.
        message_id: i64,
        /// The reactions the chat allows.
        emojis: Vec<String>,
    },
    /// Pick one of a message's links to open.
    LinkPicker {
        /// The links.
        links: Vec<String>,
    },
    /// Send the picked images as compressed photos or as files, with a caption.
    SendAsPrompt {
        /// The files (ordered; user can reorder album items before sending).
        paths: Vec<String>,
        /// The caption.
        caption: String,
        /// Hide sent media behind a Telegram spoiler blur.
        has_spoiler: bool,
    },
    /// Search the open chat.
    SearchMessages {
        /// The search text.
        query: String,
        /// Optional sender and date filters.
        filter: tgrs_core::model::ChatSearchFilter,
        /// What matched.
        results: Search<MessageEntry>,
    },
    /// Search every chat.
    GlobalSearch {
        /// The search text.
        query: String,
        /// What matched.
        results: Search<GlobalSearchHit>,
    },
    /// The open chat's pinned messages.
    PinnedMessages {
        /// The messages.
        messages: Vec<MessageEntry>,
    },
    /// The open forum's topics.
    Topics,
    /// A chat's or person's profile with its shared media.
    Profile {
        /// The chat.
        chat_id: i64,
        /// The shared-media tab.
        tab: SharedMediaFilter,
        /// The tab's messages.
        items: Vec<MessageEntry>,
        /// The tab is loading.
        loading: bool,
        /// How many there are of each kind, once that is known; only where a profile is in
        /// sections.
        counts: MediaCounts,
        /// The tab is shown instead of the profile, where that is in sections.
        media: bool,
    },
    /// Edit the user's own profile.
    EditProfile {
        /// The profile as it was opened.
        original: ProfileEdit,
        /// The profile as edited.
        draft: ProfileEdit,
        /// The field being edited.
        field: ProfileField,
        /// Waiting for Telegram to save it.
        saving: bool,
    },
    /// The account's active sessions.
    Sessions {
        /// The sessions, once loaded.
        sessions: Option<Vec<SessionEntry>>,
    },
    /// Storage use and clearing the cache.
    Storage {
        /// The usage, once loaded.
        usage: Option<StorageUsage>,
    },
    /// Downloads and uploads.
    Downloads,
    /// Blocked people and chats.
    BlockedList {
        /// The list, once loaded.
        blocked: Option<Vec<BlockedSender>>,
    },
    /// Privacy settings.
    PrivacySettings {
        /// The settings, once loaded.
        settings: Option<PrivacySettings>,
    },
    /// Notification settings.
    NotificationSettings {
        /// The settings, once loaded.
        settings: Option<NotificationSettings>,
    },
    /// Report a chat or messages, step by step as Telegram asks.
    Report {
        /// The chat.
        chat_id: i64,
        /// The messages; empty to report the whole chat.
        message_ids: Vec<i64>,
        /// Where the report stands.
        stage: ReportStage,
        /// The comment, when Telegram asks for one.
        comment: String,
    },
    /// Open a chat by `@username`.
    FindChat {
        /// The username typed.
        query: String,
        /// Where the lookup stands.
        lookup: Lookup,
    },
    /// Keyboard shortcuts and commands.
    CommandGuide,
    /// Disclosure details for an official Telegram sponsored message.
    SponsoredInfo {
        /// Channel chat id.
        chat_id: i64,
        /// The sponsored message.
        message: SponsoredMessage,
    },
    /// Pick a timed mute duration (`1h`, `8h`, `2d`, `Forever`, `Unmute`).
    #[cfg(feature = "timed-ttl")]
    TimedMutePicker {
        /// Chat to mute/unmute.
        chat_id: i64,
    },
    /// Pick a per-chat auto-delete timer (`Off`, `1d`, `1w`, `1m`).
    #[cfg(feature = "timed-ttl")]
    ChatAutoDeletePicker {
        /// Chat whose history TTL to update.
        chat_id: i64,
    },
    /// Global default auto-delete timer and account self-destruct inactivity TTL.
    #[cfg(feature = "timed-ttl")]
    TtlSettings {
        /// Current default auto-delete timer (seconds); `None` while loading.
        default_auto_delete_secs: Option<i32>,
        /// Current account self-destruct inactivity period (days); `None` while loading.
        account_ttl_days: Option<i32>,
    },
    /// List of group members who have read a sent message.
    #[cfg(feature = "timed-ttl")]
    ReadBy {
        /// Chat id.
        chat_id: i64,
        /// Message id.
        message_id: i64,
        /// Loaded read participants; `None` while loading.
        participants: Option<Vec<tgrs_core::model::ReadParticipant>>,
    },
    /// Searchable Telegram contacts book.
    #[cfg(feature = "contacts")]
    Contacts {
        /// Search filter text.
        filter: String,
        /// Loaded contacts; `None` while loading.
        contacts: Option<Vec<tgrs_core::model::ContactRecord>>,
    },
    /// Add a new contact (`First [Last] +1234567890`).
    #[cfg(feature = "contacts")]
    AddContact {
        /// Input string to parse.
        query: String,
    },
    /// Prompt to enter a schedule time (`+15m`, `14:30`, `YYYY-MM-DD HH:MM`, or `online`).
    #[cfg(feature = "scheduled-messages")]
    SchedulePrompt {
        /// Target chat id.
        chat_id: i64,
        /// Composer text captured for scheduling.
        text: String,
        /// User schedule specification input.
        input: String,
    },
    /// Pending scheduled messages in a chat.
    #[cfg(feature = "scheduled-messages")]
    ScheduledMessages {
        /// Chat id.
        chat_id: i64,
        /// Loaded scheduled messages; `None` while loading.
        messages: Option<Vec<tgrs_core::model::ScheduledMessageEntry>>,
    },
    /// Locally stashed drafts ready to restore into the composer.
    #[cfg(feature = "scheduled-messages")]
    Stash,
    /// Websites logged in via Telegram Login Widget.
    #[cfg(feature = "extended-profile")]
    WebSessions {
        /// Loaded web authorizations; `None` while loading.
        sessions: Option<Vec<tgrs_core::model::WebAuthorization>>,
    },
    /// Scannable QR code for a `https://t.me/<username>` profile link.
    #[cfg(feature = "extended-profile")]
    ProfileQr {
        /// Target profile URL.
        link: String,
    },
    /// Edit own birthday, linked personal channel, and profile accent color.
    #[cfg(feature = "extended-profile")]
    ExtendedProfileEditor {
        /// Birthday input string (`DD.MM` or `DD.MM.YYYY`, empty clears).
        birthday: String,
    },
    /// Telegram Cloud Themes manager & `.tdesktop-theme` import/export hub.
    #[cfg(feature = "tdesktop-theme")]
    CloudThemes {
        /// Loaded cloud themes; `None` while loading.
        themes: Option<Vec<tgrs_core::model::CloudTheme>>,
    },
    /// Create or edit a Telegram Cloud Theme (`Title #accent [#out] [dark|light]`).
    #[cfg(feature = "tdesktop-theme")]
    CloudThemeEditor {
        /// `Some((id, access_hash))` when editing an existing cloud theme; `None` to create new.
        editing: Option<(i64, i64)>,
        /// Draft specification string.
        draft_input: String,
    },
    /// Import a local `.tdesktop-theme` or `.tdesktop-palette` file path into `theme.toml`.
    #[cfg(feature = "tdesktop-theme")]
    ImportTdesktopTheme {
        /// Local path typed by the user.
        path: String,
    },
}

impl Overlay {
    /// Nothing is shown.
    pub fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }

    /// The text of the overlay's input box, if it has one.
    pub fn input(&self) -> Option<&str> {
        match self {
            Self::ForwardPicker { filter, .. } => Some(filter),
            #[cfg(feature = "contacts")]
            Self::Contacts { filter, .. } => Some(filter),
            #[cfg(feature = "contacts")]
            Self::AddContact { query } => Some(query),
            #[cfg(feature = "scheduled-messages")]
            Self::SchedulePrompt { input, .. } => Some(input),
            #[cfg(feature = "extended-profile")]
            Self::ExtendedProfileEditor { birthday } => Some(birthday),
            #[cfg(feature = "tdesktop-theme")]
            Self::CloudThemeEditor { draft_input, .. } => Some(draft_input),
            #[cfg(feature = "tdesktop-theme")]
            Self::ImportTdesktopTheme { path } => Some(path),
            Self::SendAsPrompt { caption, .. } => Some(caption),
            Self::SearchMessages { query, .. }
            | Self::GlobalSearch { query, .. }
            | Self::FindChat { query, .. } => Some(query),
            Self::Report {
                comment,
                stage: ReportStage::Write { .. },
                ..
            } => Some(comment),
            Self::EditProfile { draft, field, .. } => Some(draft.get(*field)),
            _ => None,
        }
    }

    /// Sets the text of the overlay's input box; `false` when it has none.
    pub fn set_input(&mut self, text: String) -> bool {
        match self {
            Self::ForwardPicker { filter: s, .. }
            | Self::SendAsPrompt { caption: s, .. }
            | Self::SearchMessages { query: s, .. }
            | Self::GlobalSearch { query: s, .. }
            | Self::Report { comment: s, .. } => *s = text,
            #[cfg(feature = "contacts")]
            Self::Contacts { filter: s, .. } | Self::AddContact { query: s } => *s = text,
            #[cfg(feature = "scheduled-messages")]
            Self::SchedulePrompt { input: s, .. } => *s = text,
            #[cfg(feature = "extended-profile")]
            Self::ExtendedProfileEditor { birthday: s } => *s = text,
            #[cfg(feature = "tdesktop-theme")]
            Self::CloudThemeEditor { draft_input: s, .. }
            | Self::ImportTdesktopTheme { path: s } => *s = text,
            Self::FindChat { query, lookup } => {
                *query = text;
                *lookup = Lookup::Typing;
            }
            Self::EditProfile { draft, field, .. } => draft.set(*field, text),
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests;
