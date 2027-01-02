//! The shared frontend state machine: what every frontend (Ratatui, Xilem, GPUI,
//! Rune) shows and does, without a toolkit.
//!
//! A frontend owns one [`Session`]. It turns its input (keys, clicks, typed text) and the
//! backend's [`BackendEvent`]s into [`Action`]s, hands them to [`Session::update`], sends the
//! returned [`Effects::commands`] to the backend, applies the other [`Effects`] to its
//! widgets (scroll, input boxes, focus), and draws from the session's state. All wording,
//! what's enabled, what a click does, and which requests go out are decided here, once.
//! What goes away by itself does so once the frontend runs [`Action::TimePassed`], after the
//! time [`Session::next_change`] says.

use tgrs_i18n::t;

mod albums;
pub mod auth;
pub mod composer;
pub mod media;
pub mod overlay;
pub mod pointed;
pub mod question;
pub mod shortcuts;
pub mod sidebar;
#[cfg(test)]
pub(crate) mod test_support;
pub mod text_selection;
pub mod timeline;
pub mod view_model;

use std::{
    collections::{HashMap, HashSet},
    ops::Range,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use tgrs_client::{SendAs, store::Store};
#[cfg(feature = "timed-ttl")]
use tgrs_core::model::MuteDuration;
use tgrs_core::model::{
    ChatCommand, ChatFolderFilter, ChatKind, EntityTarget, MediaFile, MessageEntry, ProfileField,
    SharedMediaFilter, StickerEntry, StickerSetEntry, TdMessageReplyTo, TdMessageSender,
    format_short_timestamp_at, format_timestamp_at, one_line, parse_username, time_in_zone,
};

use self::{
    albums::LastAlbums,
    auth::AuthState,
    composer::{ComposerState, PickerTab},
    media::MediaState,
    overlay::{Lookup, Overlay, ReportStage, Search, SettingsPage},
    pointed::Pointed,
    question::{Ask, Question},
    sidebar::SidebarState,
    text_selection::TextSelection,
    timeline::{Edge, RowLayout, TimelineChange, TimelineScroll, TimelineState, day_label_in_zone},
    view_model::{
        composer::GRID_RESULTS,
        layout::{NarrowPane, PanelLayout},
        message::{MediaLook, body_entity_at_byte, text_vm},
    },
};
use crate::{
    bridge::{AuthAnswer, AuthPrompt, BackendCommand, BackendEvent, Panel, ReportRequest},
    notifier::window_title,
    qr::{self, Qr},
    settings::{Media as MediaSettings, SharedSettings},
    theme::{
        Theme,
        chat::{
            Amounts, Bare, Beside, BotButtons, Dates, Files, Initials, Loading, MediaPlace,
            PictureTime, PinnedStrip, SenderNames, Statuses,
        },
        chat_list::{self, ChatList},
        menus::{Albums, Confirm, Menus},
        panels::{InfoProfile, Panel as ThemePanel},
        sign_in::SignIn,
        watch::Change,
    },
};

/// How many chats' avatars are fetched for the top of the list.
const AVATARS: usize = 32;
/// How many chats' avatars are fetched in low-memory mode.
const AVATARS_LOW_MEMORY: usize = 16;
/// How many of the newest messages get their previews fetched, and of those around one that
/// comes into view.
const PREVIEW_WINDOW: usize = 24;
/// How many in low-memory mode.
const PREVIEW_WINDOW_LOW_MEMORY: usize = 12;
/// GIFs and stickers that move are fetched without being asked up to this size.
const MOVING_MAX_BYTES: i64 = 4 * 1024 * 1024;
/// Known media files kept across a chat switch before the rest are forgotten.
const MAX_FILES: usize = 128;
/// The same in low-memory mode.
const MAX_FILES_LOW_MEMORY: usize = 48;
/// Rows from an end of the loaded messages where more are loaded.
const LOAD_MORE_ROWS: usize = 6;
/// Told when what's typed can't be a username.
pub fn invalid_username() -> &'static str {
    t!("notice-username-rules")
}
/// Characters of a message quoted in the reply bar.
const REPLY_SNIPPET: usize = 64;

/// Resolves a numeric user id, username, or display name substring against cached users.
fn resolve_sender_hint_in_store(store: &Store, hint: &str) -> Option<i64> {
    if let Ok(id) = hint.parse::<i64>() {
        return Some(id);
    }
    let needle = hint.to_ascii_lowercase();
    let users = store.users();
    for user in users.values() {
        if user
            .active_usernames
            .iter()
            .any(|u| u.eq_ignore_ascii_case(&needle))
            || user.full_name().to_ascii_lowercase().contains(&needle)
        {
            return Some(user.id);
        }
    }
    None
}

/// The current time, injected so the session runs in tests without a clock.
pub trait Clock: Send + Sync {
    /// Seconds since the Unix epoch.
    fn now_unix(&self) -> i64;
    /// The monotonic time, for how long ago someone started typing.
    fn now_instant(&self) -> Instant;
    /// Time zone used when formatting timestamps for display.
    fn time_zone(&self) -> jiff::tz::TimeZone {
        jiff::tz::TimeZone::UTC
    }
}

/// The system clock.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_unix(&self) -> i64 {
        jiff::Timestamp::now().as_second()
    }

    fn now_instant(&self) -> Instant {
        Instant::now()
    }

    fn time_zone(&self) -> jiff::tz::TimeZone {
        jiff::tz::TimeZone::system()
    }
}

/// The settings the session reads.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SessionConfig {
    /// `[app] low_memory`: smaller caches and fewer prefetches.
    pub low_memory: bool,
    /// `[media]`: which previews load without being asked.
    pub media: MediaSettings,
    /// `[notifications] unread_in_title`: the window's title tells unread messages.
    pub unread_in_title: bool,
    /// The frontend loads pictures itself: avatars and previews aren't fetched for it.
    pub no_pictures: bool,
    /// The widest a picture in a message is, in logical pixels: the theme's
    /// `[chat] media_max_width`.
    pub media_max_width: f32,
    /// Seconds between two messages of one group at most.
    pub group_gap: i32,
    /// `[app] send_with_ctrl_enter`: `Ctrl+Enter` sends, `Enter` inserts a newline.
    pub send_with_ctrl_enter: bool,
    /// `[telegram.proxy]`: Telegram is reached through a proxy.
    pub proxied: bool,
    /// What the frontend can draw as `theme.toml` asks for it; the rest of what follows stays
    /// as it is by default.
    pub parts: &'static [Part],
    /// The screens to sign in with: the theme's `[sign_in]`.
    pub sign_in: SignIn,
    /// How QR codes are made: the theme's `[qr]`.
    pub qr: qr::Style,
    /// How long a [`Status`] is shown: the theme's `[panels.status] seconds`; without it, until
    /// the next one.
    pub status_time: Option<Duration>,
    /// How days are written: the theme's `[chat] dates`.
    pub dates: Dates,
    /// The letters in a picture without a photo: the theme's `[chat] initials`.
    pub initials: Initials,
    /// Where a message tells who it is from: the theme's `[chat] sender_names`.
    pub sender_names: SenderNames,
    /// How the status of the other side of a chat begins: the theme's `[chat] statuses`.
    pub statuses: Statuses,
    /// What the rows of the chat list tell: the theme's `[chat_list]`.
    pub chat_list: ChatList,
    /// What the strip of pinned messages tells: the theme's `[chat] pinned`.
    pub pinned: PinnedStrip,
    /// Where pictures are in a message: the theme's `[chat] media`.
    pub pictures: MediaPlace,
    /// How long something takes and how large it is: the theme's `[chat] amounts`.
    pub amounts: Amounts,
    /// What files look like: the theme's `[chat] files`.
    pub files: Files,
    /// Where it is seen how much of them is loaded: the theme's `[chat] loading`.
    pub loading: Loading,
    /// What has no bubble: the theme's `[chat] bare`.
    pub bare: Bare,
    /// When the time on a picture is seen: the theme's `[chat] picture_time`.
    pub picture_time: PictureTime,
    /// Where the buttons of bots are: the theme's `[chat] bot_buttons`.
    pub bot_buttons: BotButtons,
    /// The buttons beside a message: the theme's `[chat] beside`.
    pub beside: Beside,
    /// What is in the menus: the theme's `[menus]`.
    pub menus: Menus,
    /// Each thing in a menu has an icon of its own: the theme's `[icons] own`.
    pub own_icons: bool,
    /// How profiles are shown: the theme's `[panels.info] profile`.
    pub profile: InfoProfile,
    /// They don't tell their IDs: the theme's `[panels.info] ids`.
    pub hide_ids: bool,
    /// `[sounds]` has a `click` sound configured with positive volume.
    pub has_click_sound: bool,
}

/// A part of `theme.toml` that changes what the session tells, and not only how it is drawn: a
/// frontend has to be made for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// `[sign_in]`.
    SignIn,
    /// `[qr]`.
    Qr,
    /// `[chat] dates`.
    Dates,
    /// `[chat] initials`.
    Initials,
    /// `[chat] sender_names`.
    SenderNames,
    /// `[chat] statuses`.
    Statuses,
    /// `[chat] pinned`.
    Pinned,
    /// `[chat] media`.
    Pictures,
    /// `[chat] amounts`.
    Amounts,
    /// `[chat] files`.
    Files,
    /// `[chat] loading`.
    Loading,
    /// `[chat] bare`.
    Bare,
    /// `[chat] picture_time`.
    PictureTime,
    /// `[chat] bot_buttons`.
    BotButtons,
    /// `[chat] beside`.
    Beside,
    /// `[chat_list]`.
    ChatList,
    /// `[menus]`.
    Menus,
    /// `[icons] own`.
    OwnIcons,
    /// `[panels.info] profile`.
    Profile,
    /// `[panels.info] ids`.
    ProfileIds,
}

impl Part {
    /// All of them.
    pub const ALL: &'static [Self] = &[
        Self::SignIn,
        Self::Qr,
        Self::Dates,
        Self::Initials,
        Self::SenderNames,
        Self::Statuses,
        Self::Pinned,
        Self::Pictures,
        Self::Amounts,
        Self::Files,
        Self::Loading,
        Self::Bare,
        Self::PictureTime,
        Self::BotButtons,
        Self::Beside,
        Self::ChatList,
        Self::Menus,
        Self::OwnIcons,
        Self::Profile,
        Self::ProfileIds,
    ];
}

impl SessionConfig {
    /// For a frontend that draws these `parts` of `theme`.
    pub fn drawing(mut self, parts: &'static [Part], theme: &Theme) -> Self {
        self.parts = parts;
        self.follow(theme);
        self
    }

    /// How messages show what is in them besides their text.
    pub(crate) fn media_look(&self) -> MediaLook {
        MediaLook {
            pictures: self.pictures,
            files: self.files,
            bare: self.bare,
            bot_buttons: self.bot_buttons,
        }
    }

    /// Takes from `theme` what is the session's.
    fn follow(&mut self, theme: &Theme) {
        self.media_max_width = theme.chat.media_max_width;
        self.group_gap = theme.chat.group_window_secs;
        self.status_time = Some(theme.panels.status_time);
        self.has_click_sound = theme
            .sounds
            .get(crate::theme::sounds::SoundEvent::Click)
            .is_some()
            && theme.sounds.volume > 0.0;
        for part in self.parts {
            match part {
                Part::SignIn => self.sign_in = theme.sign_in,
                Part::Qr => self.qr = theme.qr.style(&theme.tokens),
                Part::Dates => self.dates = theme.chat.dates,
                Part::Initials => self.initials = theme.chat.initials,
                Part::SenderNames => self.sender_names = theme.chat.sender_names,
                Part::Statuses => self.statuses = theme.chat.statuses,
                Part::Pinned => self.pinned = theme.chat.pinned,
                Part::Pictures => self.pictures = theme.chat.media,
                Part::Amounts => self.amounts = theme.chat.amounts,
                Part::Files => self.files = theme.chat.files,
                Part::Loading => self.loading = theme.chat.loading,
                Part::Bare => self.bare = theme.chat.bare,
                Part::PictureTime => self.picture_time = theme.chat.picture_time,
                Part::BotButtons => self.bot_buttons = theme.chat.bot_buttons,
                Part::Beside => self.beside = theme.chat.beside,
                Part::ChatList => self.chat_list = theme.chat_list,
                Part::Menus => self.menus.clone_from(&theme.menus),
                Part::OwnIcons => self.own_icons = theme.icons.own,
                Part::Profile => self.profile = theme.panels.info_profile,
                Part::ProfileIds => self.hide_ids = !theme.panels.info_ids,
            }
        }
    }
}

impl From<&SharedSettings> for SessionConfig {
    fn from(s: &SharedSettings) -> Self {
        let mut config = Self {
            low_memory: s.app.low_memory,
            media: s.media,
            unread_in_title: s.notifications.unread_in_title,
            no_pictures: false,
            send_with_ctrl_enter: s.app.send_with_ctrl_enter,
            proxied: s.telegram.proxy.is_some(),
            ..Self::default()
        };
        config.follow(&s.theme);
        config
    }
}

/// A line in the status bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    /// What it says.
    pub text: String,
    /// It reports a failure.
    pub is_error: bool,
    /// When it goes away.
    until: Option<Instant>,
}

/// A text box a frontend draws; the session says when its text changes or it takes focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Input {
    /// The sign-in form's main field.
    Auth,
    /// The sign-in form's second field (last name).
    AuthSecondary,
    /// The calling code of the phone number, where it has a field of its own.
    AuthCallingCode,
    /// Search filter inside the sign-in country picker.
    AuthCountrySearch,
    /// The chat list's search box.
    ChatFilter,
    /// The message composer.
    Composer,
    /// The open overlay's text box.
    Overlay,
}

/// The menu opened on a chat or a message (a right-click menu or an actions popup).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    /// A chat's actions.
    Chat {
        /// The chat.
        chat_id: i64,
    },
    /// The open chat's actions, from the button over its messages.
    OpenChat {
        /// The chat.
        chat_id: i64,
    },
    /// A message's actions.
    Message {
        /// The chat.
        chat_id: i64,
        /// The message.
        message_id: i64,
    },
    /// The composer send button's actions (e.g. send without sound).
    Send,
}

/// Something done to a chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatOp {
    /// Run a command on it.
    Run(ChatCommand),
    /// Move a pinned chat up (`true`) or down.
    MovePin(bool),
    /// Open its profile.
    Profile,
    /// Open the timed mute picker (`1h` / `8h` / `2d` / `Forever` / `Unmute`).
    #[cfg(feature = "timed-ttl")]
    TimedMute,
    /// Turn its sound off for a while.
    #[cfg(feature = "timed-ttl")]
    MuteFor(MuteDuration),
    /// Open the per-chat auto-delete timer picker.
    #[cfg(feature = "timed-ttl")]
    AutoDelete,
}

/// Something done to a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessageOp {
    /// Reply to it.
    Reply,
    /// Reply quoting this part of its text.
    QuoteReply(String),
    /// Edit it.
    Edit,
    /// Replace the media attachment of an own media message.
    ReplaceMedia,
    /// Forward it.
    Forward,
    /// Pin or unpin it immediately.
    TogglePin,
    /// Open the pin confirmation dialog (`Pin silently` / `Only for me`).
    PinPrompt,
    /// Add it to the selection.
    Select,
    /// Copy its text.
    Copy,
    /// Copy this part of its text (a mouse selection).
    CopyText(String),
    /// Copy its code blocks.
    CopyCode,
    /// Copy its image attachment to the system clipboard.
    CopyImage,
    /// Copy its media filename to the system clipboard.
    CopyFilename,
    /// Reveal its downloaded media file in the system file manager.
    ShowInFolder,
    /// Copy its link.
    CopyLink,
    /// Open its link, or pick one when it has several.
    OpenLink,
    /// Jump to the message it replies to.
    GoToReply,
    /// Open its media with the default application.
    OpenMedia,
    /// Save its media to the download directory.
    SaveMedia,
    /// Ask for the reactions the chat allows.
    LoadReactions,
    /// Toggle this reaction.
    React(String),
    /// Reveal or hide its spoilers.
    ToggleSpoiler,
    /// Report it.
    Report,
    /// Delete it, for everyone too when `true`.
    Delete(bool),
    /// Delete it, and ask for whom.
    DeletePrompt,
    /// Inspect members who read this outgoing message.
    #[cfg(feature = "timed-ttl")]
    SeenBy,
    /// Save the sender of a shared contact card into Telegram Contacts.
    #[cfg(feature = "contacts")]
    AddContactFromMessage,
    /// Open the private chat with the Telegram user in a shared contact card.
    #[cfg(feature = "contacts")]
    OpenContactChat,
}

/// An overlay to open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Open {
    /// The main menu (toggles).
    MainMenu,
    /// A categorized Settings page.
    Settings(SettingsPage),
    /// Search the open chat.
    SearchMessages,
    /// Search every chat.
    GlobalSearch,
    /// The open chat's pinned messages.
    PinnedMessages,
    /// The open forum's topics.
    Topics,
    /// A chat's profile and shared media.
    Profile(i64),
    /// Edit the user's own profile.
    EditProfile,
    /// Active sessions.
    Sessions,
    /// Storage use.
    Storage,
    /// Downloads.
    Downloads,
    /// Blocked people.
    BlockedList,
    /// Privacy settings.
    Privacy,
    /// Global auto-delete & account self-destruct TTL settings.
    #[cfg(feature = "timed-ttl")]
    TtlSettings,
    /// Searchable Telegram contacts book.
    #[cfg(feature = "contacts")]
    Contacts,
    /// Add a new contact by name + phone number.
    #[cfg(feature = "contacts")]
    AddContact,
    /// Open the schedule-message prompt for the current composer text.
    #[cfg(feature = "scheduled-messages")]
    SchedulePrompt,
    /// Open the list of pending scheduled messages in the open chat.
    #[cfg(feature = "scheduled-messages")]
    ScheduledMessages,
    /// Open the local Message Stash drawer.
    #[cfg(feature = "scheduled-messages")]
    Stash,
    /// Open connected Telegram Login Widget websites.
    #[cfg(feature = "extended-profile")]
    WebSessions,
    /// Open scannable QR code for `chat_id`'s `t.me/<username>` link.
    #[cfg(feature = "extended-profile")]
    ProfileQr(i64),
    /// Open extended profile editor (birthday, personal channel, profile accent color).
    #[cfg(feature = "extended-profile")]
    ExtendedProfileEditor,
    /// Open Cloud Themes & `.tdesktop-theme` import/export manager.
    #[cfg(feature = "tdesktop-theme")]
    CloudThemes,
    /// Open Cloud Theme Editor (`None` to create, `Some((id, access_hash, seed_text))` to update).
    #[cfg(feature = "tdesktop-theme")]
    CloudThemeEditor(Option<(i64, i64, String)>),
    /// Open `.tdesktop-theme` / `.tdesktop-palette` file path import prompt.
    #[cfg(feature = "tdesktop-theme")]
    ImportTdesktopTheme,
    /// Notification settings (of a chat, or the defaults).
    NotificationSettings(Option<i64>),
    /// Open a chat by `@username`.
    FindChat,
    /// Keyboard shortcuts.
    CommandGuide,
}

/// Everything that can happen to a session: what the user did and what the backend said.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// The backend reported something.
    Backend(BackendEvent),
    /// A backend request that changes nothing in the session (mute, terminate a session,
    /// open a URL...).
    Command(BackendCommand),

    /// The sign-in form's main field changed.
    SetAuthInput(String),
    /// Types the calling code, where it has a field of its own.
    SetAuthCallingCode(String),
    /// The sign-in form's second field changed.
    SetAuthSecondary(String),
    /// A key that is no digit was pressed in this cell of a code.
    ShakeAuthCell(usize),
    /// Submit the sign-in form.
    SubmitAuth,
    /// Advance past the initial sign-in welcome screen.
    AuthStart,
    /// Return to the previous step of the sign-in flow.
    AuthBack,
    /// Switch from QR sign-in to phone number entry.
    AuthUsePhone,
    /// Open or close the searchable country picker on the Phone sign-in step.
    ToggleAuthCountryPicker,
    /// The sign-in country search text changed.
    SetAuthCountryQuery(String),
    /// Pick a country by ISO2 code on the Phone sign-in step.
    PickAuthCountry(&'static str),
    /// Picks the first country that the search found.
    PickFoundAuthCountry,
    /// Sign in with a QR code instead of a phone number.
    UseQrLogin,
    /// Sign in with this phone number, whatever step is asked for now.
    SignInWithPhone(String),
    /// Save the current composer draft into the local Message Stash (`Ctrl+S`).
    #[cfg(feature = "scheduled-messages")]
    StashComposer,
    /// Restore stashed draft at `index` back into the composer.
    #[cfg(feature = "scheduled-messages")]
    RestoreStashed(usize),
    /// Remove stashed draft at `index` from the local Message Stash.
    #[cfg(feature = "scheduled-messages")]
    DeleteStashed(usize),
    /// Press an inline keyboard button on a bot message.
    #[cfg(feature = "bot-keyboards")]
    PressInlineButton {
        /// Message carrying the inline keyboard.
        message_id: i64,
        /// Button action.
        action: tgrs_core::model::InlineButtonAction,
    },
    /// Send a bot custom reply keyboard button's text into the open chat.
    #[cfg(feature = "bot-keyboards")]
    SendReplyKeyboardButton(String),
    /// Send `/start` to start a conversation with a bot.
    #[cfg(feature = "bot-keyboards")]
    BotStart,
    /// Toggle phone number privacy masking in profile views.
    #[cfg(feature = "extended-profile")]
    ToggleHidePhoneNumber,
    /// Ask for the login code again, sent another way.
    ResendCode,

    /// The chat list's search text changed.
    SetChatFilter(String),
    /// Write in the chat list's search box.
    FocusChatFilter,
    /// Show a folder tab.
    SetFolder(ChatFolderFilter),
    /// Move `n` folder tabs (wrapping).
    StepFolder(isize),
    /// Switch between the archive and all chats.
    ToggleArchiveFolder,
    /// Open the chat `n` rows away from the open one.
    StepChat(isize),
    /// Open a chat.
    OpenChat(i64),
    /// Open the `n`th pinned chat of the folder.
    OpenPinnedSlot(usize),
    /// Open Saved Messages.
    OpenSavedMessages,
    /// Show the forum's topics in the chat list (or the chats again when it already is).
    ToggleForumTopics(i64),
    /// Leave the forum's topics for the chat list.
    CloseForumTopics,
    /// Show a forum topic (`None`: all of the forum).
    SelectTopic(Option<i32>),
    /// Mark the open chat read.
    MarkOpenChatRead,
    /// Do something to a chat.
    Chat(ChatOp, i64),

    /// Open the menu of a chat or a message.
    OpenMenu(Menu),
    /// Close the menu.
    CloseMenu,
    /// Do something to a message of the open chat.
    Message(MessageOp, i64),

    /// Do `action` once it's asked a second time in a row: it can't be undone.
    Confirm {
        /// Tells it from the others waiting for confirmation.
        key: String,
        /// What to do.
        action: Box<Action>,
    },
    /// Forget what waits to be confirmed: another entry is highlighted.
    Disarm,
    /// The time [`Session::next_change`] told of is over.
    TimePassed,

    /// The pointer came over this part of a message that has [`Corners::listens`], or left it.
    ///
    /// [`Corners::listens`]: view_model::message::beside::Corners::listens
    PointedAt(i64, pointed::Spot, bool),

    /// Load more chats (the view reached the end of the chat list).
    LoadMoreChats,
    /// These rows of the chat list are in view.
    ChatsShown(Range<usize>),
    /// Load older history (the view reached the top).
    LoadMoreHistory,
    /// Load newer history (the view reached the bottom of what's loaded).
    LoadNewerHistory,
    /// Load the pictures of this message and those around it (the view reached it).
    LoadPreviews(i64),
    /// Record that a sponsored message in the open channel became visible.
    ViewSponsoredMessage {
        /// Channel chat id.
        chat_id: i64,
        /// Sponsored message id.
        message_id: i64,
    },
    /// Open a sponsored message's action destination and report the click.
    ClickSponsoredMessage {
        /// Channel chat id.
        chat_id: i64,
        /// Sponsored message id.
        message_id: i64,
    },
    /// Show disclosure information about a sponsored message.
    OpenSponsoredInfo {
        /// Channel chat id.
        chat_id: i64,
        /// Sponsored message id.
        message_id: i64,
    },
    /// Jump to a loaded message, remembering `from` to return to.
    JumpTo {
        /// The message.
        message_id: i64,
        /// Where the jump started, for the return button.
        from: Option<i64>,
    },
    /// Jump to a message of any chat (a global search hit).
    JumpToChatMessage {
        /// The chat.
        chat_id: i64,
        /// The message.
        message_id: i64,
    },
    /// The corner button: return to where a jump started, or to the newest message
    /// (always when `true`).
    ScrollDownOrReturn(bool),
    /// Jump to the pinned message the strip shows and move the strip to the next one.
    CyclePinned,
    /// Hide the pinned strip of the open chat until another message is pinned.
    HidePinned,
    /// Jump to the next unread mention.
    JumpNextMention,
    /// Jump to the next message with an unread reaction.
    JumpNextUnreadReaction,
    /// Cycle most-recently-used chats (`true` = `Ctrl+Tab`, `false` = `Ctrl+Shift+Tab`).
    StepMruChat(bool),
    /// Jump to the first (`false` = `Ctrl+Alt+Home`) or last (`true` = `Ctrl+Alt+End`) chat.
    JumpEdgeChat(bool),
    /// Set a date filter on the open `SearchMessages` overlay (`min_date`, `max_date`) and re-run search.
    SetSearchDateFilter {
        /// Inclusive lower bound (Unix seconds).
        min_date: Option<i32>,
        /// Inclusive upper bound (Unix seconds).
        max_date: Option<i32>,
    },
    /// Clear active sender/date filters on the open `SearchMessages` overlay.
    ClearSearchFilters,
    /// Quit the application (`Ctrl+Q` / `Ctrl+W`).
    Quit,
    /// Select or deselect a message.
    ToggleSelect(i64),
    /// The left button went down on a message, beside its text: a double click replies to
    /// it, and with `toggle` (`Ctrl`) or others selected already it (un)selects it.
    MessagePress {
        /// The message.
        message_id: i64,
        /// 2 for a double click.
        clicks: usize,
        /// `Ctrl` is held.
        toggle: bool,
    },
    /// The pointer came to this message with the button down: selects all from the one
    /// pressed on to it.
    MessageDrag(i64),
    /// The left button went up.
    MessageRelease,
    /// A picture or a file of a message is clicked: opens it, or (un)selects the message
    /// while others are selected.
    MediaPress(i64),
    /// Clear the selection.
    ClearSelection,
    /// The mouse went down on byte `at` of a message's text, for the `clicks`th time: starts
    /// to select in it, or (un)selects the message while others are selected.
    TextPress {
        /// The message.
        message_id: i64,
        /// The byte of its text under the pointer.
        at: usize,
        /// 2 for a double click.
        clicks: usize,
    },
    /// The mouse moved to byte `at` of the text pressed on.
    TextDrag {
        /// The byte under the pointer.
        at: usize,
    },
    /// The mouse button went up.
    TextRelease,
    /// Activate a clicked inline entity (URL, `@mention`, `#hashtag`, `/command`, date).
    ActivateEntity(EntityTarget),
    /// Copy the `index`th fenced code block of `message_id` to the clipboard.
    CopyCodeBlock {
        /// The message containing the code block.
        message_id: i64,
        /// Zero-based index into [`MessageEntry::code_blocks`].
        index: usize,
    },
    /// Expand or collapse the `index`th expandable blockquote in `message_id`.
    ToggleBlockquote {
        /// The message containing the blockquote.
        message_id: i64,
        /// Zero-based index into [`MessageEntry::blockquotes`].
        index: usize,
    },
    /// Copy the selected messages.
    CopySelected,
    /// Forward the selected messages.
    ForwardSelected,
    /// Delete the selected messages, for everyone too when `true`.
    DeleteSelected(bool),

    /// The composer's text changed.
    SetComposerText(String),
    /// Send what the composer holds.
    SendComposer,
    /// Send what the composer holds silently (one-shot, without toggling silent mode).
    SendComposerSilent,
    /// Start editing the newest own message (`Up` in an empty composer).
    EditLastOwn,
    /// Stop replying or editing.
    CancelReplyEdit,
    /// Keep the composer's text as the chat's draft (the view left the composer).
    SaveDraft,
    /// Send the next message without a notification, or with one again.
    ToggleSilent,
    /// Pick files to send.
    PickFiles,
    /// Paste an image or files from the clipboard.
    PasteAttachment,
    /// The same if there is no text on it, which the text box pastes itself.
    PasteIfNoText,
    /// Files were dropped on the window: ask how to send them.
    DropFiles(Vec<String>),
    /// Open or close the Emoji / Stickers / GIFs picker.
    TogglePicker,
    /// Show a picker tab.
    SetPickerTab(PickerTab),
    /// Show a sticker set's stickers.
    OpenStickerSet(i64),
    /// Send a sticker.
    SendSticker(StickerEntry),
    /// Insert text at the end of the composer (an emoji).
    InsertText(String),
    /// Replace the composer's text with a `@gif` query.
    StartGifQuery(String),
    /// Send the `n`th inline-bot result.
    SendInlineResult(usize),
    /// Close the inline-bot results.
    CloseInlineResults,
    /// Move selection in the composer autocomplete popup (`-1` up, `+1` down).
    StepAutocomplete(isize),
    /// Accept the selected (or `Some(index)`) autocomplete suggestion into the composer.
    AcceptAutocomplete(Option<usize>),
    /// Dismiss the composer autocomplete popup until the text changes.
    DismissAutocomplete,
    /// Toggle disabling the link preview for the current outgoing message.
    ToggleLinkPreviewDisabled,
    /// Toggle showing the link preview above the message text.
    ToggleLinkPreviewAbove,
    /// Toggle preferring a compact small link preview thumbnail.
    ToggleLinkPreviewSmall,
    /// Toggle `Ctrl+Enter` vs `Enter` to send messages.
    ToggleSendWithCtrlEnter,
    /// Toggle media spoiler blur inside [`Overlay::SendAsPrompt`].
    ToggleSendAsSpoiler,
    /// Reorder an attachment in [`Overlay::SendAsPrompt`] (`delta`: `-1` up, `+1` down).
    MoveSendAsItem {
        /// Current item index.
        index: usize,
        /// Direction (`-1` or `+1`).
        delta: isize,
    },

    /// Open an overlay.
    Open(Open),
    /// Close the overlay.
    CloseOverlay,
    /// `Esc`: close the innermost open thing.
    Dismiss,
    /// Check the box in the open question, or uncheck it.
    CheckQuestion,
    /// Say yes to the open question.
    AnswerQuestion,
    /// Say no to it.
    CloseQuestion,
    /// The overlay's text box changed.
    SetOverlayInput(String),
    /// Submit the overlay's text box.
    SubmitOverlay,
    /// Forward as a copy or with the author.
    ToggleForwardCopy,
    /// Strip captions from forwarded media messages.
    ToggleForwardDropCaptions,
    /// Include or omit the captured composer comment when forwarding.
    ToggleForwardComment,
    /// Forward to this chat.
    ForwardTo(i64),
    /// Forward to a specific forum topic inside a chat.
    ForwardToTopic {
        /// Destination forum chat id.
        chat_id: i64,
        /// Destination topic id.
        topic_id: i32,
    },
    /// Toggle silent pinning in the pin confirmation dialog.
    TogglePinSilent,
    /// Toggle "only for me" pinning in the pin confirmation dialog.
    TogglePinOnlyForSelf,
    /// Confirm and execute pinning from the pin confirmation dialog.
    ConfirmPin,
    /// Send the files of the send-as prompt as photos (`true`) or as files.
    SendFilesAs(bool),
    /// Show a shared-media tab of the profile.
    SetProfileTab(SharedMediaFilter),
    /// Go back from them to the profile, where they are a page of their own.
    CloseProfileMedia,
    /// Load more of the profile's shared media.
    LoadMoreSharedMedia,
    /// Edit another field of the own profile.
    EditProfileField(ProfileField),
    /// Pick a reason for the open report.
    PickReportOption(String),
    /// Resize a side panel via an interactive drag splitter (clamped to tdesktop bounds).
    ResizePanel {
        /// Side panel being resized (`Folders`, `Chats`, or `Info`).
        panel: ThemePanel,
        /// Target width in logical pixels.
        width: f32,
    },
    /// Reset all runtime panel width overrides back to `theme.toml` defaults.
    ResetPanelSizes,
    /// Return from the chat pane to the sidebar while in adaptive narrow-window mode.
    NarrowBack,
}

/// What a frontend does after an update besides drawing.
#[derive(Debug, Default)]
pub struct Effects {
    /// Requests for the backend, in order.
    pub commands: Vec<BackendCommand>,
    /// Scroll the timeline.
    pub scroll: Option<TimelineScroll>,
    /// How the timeline's rows changed.
    pub timeline: Option<TimelineChange>,
    /// Text boxes whose text the session changed.
    pub inputs: Vec<(Input, String)>,
    /// The text box to focus.
    pub focus: Option<Input>,
    /// Media files were forgotten: drop the images decoded from them.
    pub media_evicted: bool,
    /// The user requested exiting the application (`Ctrl+Q` / `Ctrl+W`).
    pub quit: bool,
}

impl Effects {
    fn send(&mut self, cmd: BackendCommand) {
        self.commands.push(cmd);
    }

    fn set_input(&mut self, input: Input, text: impl Into<String>) {
        let text = text.into();
        self.inputs.retain(|(i, _)| *i != input);
        self.inputs.push((input, text));
    }
}

/// Everything a frontend shows.
pub struct Session {
    /// The Telegram data the backend keeps up to date.
    pub store: Arc<Store>,
    config: SessionConfig,
    clock: Arc<dyn Clock>,
    /// Signing in.
    pub auth: AuthState,
    /// The chat list.
    pub sidebar: SidebarState,
    /// The albums at the end of its chats.
    albums: LastAlbums,
    /// The open chat's messages.
    pub timeline: TimelineState,
    /// The composer.
    pub composer: ComposerState,
    /// The overlay shown.
    pub overlay: Overlay,
    /// The menu open on a chat or message.
    pub menu: Option<Menu>,
    /// Media files on disk.
    pub media: MediaState,
    /// The status bar's line.
    pub status: Option<Status>,
    /// Current backend connection state (defaults to [`tgrs_client::ConnectionState::Connected`]).
    pub connection_state: tgrs_client::ConnectionState,
    /// Unread messages over all chats.
    pub unread: i32,
    /// Runtime panel widths and adaptive narrow-window navigation state.
    pub layout: PanelLayout,
    /// The QR code on the screen, made again only when it shows something else.
    qr: Option<Qr>,
    /// When `Some(message_id)`, the next picked file replaces that message's media instead of sending new files.
    pending_replace_media: Option<i64>,
    /// The newest pinned message of each chat whose strip is hidden.
    hidden_pins: HashMap<i64, i64>,
    /// The [`Action::Confirm`] asked once.
    armed: Option<String>,
    /// What is asked in a box over the window, which takes everything somebody does until it is
    /// answered.
    pub question: Option<Question>,
    /// Locally stashed drafts for quick recall (`Ctrl+S`).
    #[cfg(feature = "scheduled-messages")]
    pub stashed: Vec<tgrs_core::model::StashedMessage>,
    /// Message id whose one-time reply keyboard was dismissed after pressing a button.
    #[cfg(feature = "bot-keyboards")]
    pub(crate) dismissed_reply_keyboard_msg: Option<i64>,
    /// Mask phone numbers in profile headers for privacy on shared screens.
    #[cfg(feature = "extended-profile")]
    pub hide_phone_number: bool,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("auth", &self.auth)
            .field("overlay", &self.overlay)
            .field("menu", &self.menu)
            .finish_non_exhaustive()
    }
}

impl Session {
    pub(crate) fn today(&self) -> jiff::civil::Date {
        time_in_zone(self.clock.now_unix() as i32, &self.clock.time_zone()).date()
    }

    pub(crate) fn local_time(&self, timestamp: i32) -> jiff::ZonedDateTime {
        time_in_zone(timestamp, &self.clock.time_zone())
    }

    pub(crate) fn format_timestamp(&self, timestamp: i32) -> String {
        format_timestamp_at(timestamp, self.today(), &self.clock.time_zone())
    }

    pub(crate) fn format_short_timestamp(&self, timestamp: i32) -> String {
        /// For how many seconds a message counts as new.
        const NEW: i64 = 20 * 3600;

        let today = self.today();
        if self.config.dates == Dates::Short {
            return format_short_timestamp_at(timestamp, today, &self.clock.time_zone());
        }
        let time = self.local_time(timestamp);
        let age = self.clock.now_unix() - i64::from(timestamp);
        let days = time.date().duration_until(today).as_hours() / 24;
        let format = match days.abs() {
            _ if age.abs() < NEW => "%H:%M",
            0..=6 => "%a",
            _ => "%d.%m.%y",
        };
        time.strftime(format).to_string()
    }

    /// A session over `store`, before sign-in.
    pub fn new(store: Arc<Store>, config: SessionConfig, clock: Arc<dyn Clock>) -> Self {
        Self {
            auth: AuthState::new(config.sign_in),
            store,
            config,
            clock,
            sidebar: SidebarState::default(),
            albums: LastAlbums::default(),
            timeline: TimelineState::default(),
            composer: ComposerState::default(),
            overlay: Overlay::None,
            menu: None,
            media: MediaState::default(),
            status: None,
            connection_state: tgrs_client::ConnectionState::Connected,
            unread: 0,
            layout: PanelLayout::default(),
            qr: None,
            pending_replace_media: None,
            hidden_pins: HashMap::new(),
            armed: None,
            question: None,
            #[cfg(feature = "scheduled-messages")]
            stashed: Vec::new(),
            #[cfg(feature = "bot-keyboards")]
            dismissed_reply_keyboard_msg: None,
            #[cfg(feature = "extended-profile")]
            hide_phone_number: false,
        }
    }

    /// Whether `Ctrl+Enter` sends messages (`Enter` inserts a newline).
    pub fn send_with_ctrl_enter(&self) -> bool {
        self.config.send_with_ctrl_enter
    }

    /// Computes active composer autocomplete trigger and suggestions (respecting dismissal).
    pub fn composer_autocomplete(
        &self,
    ) -> Option<(
        composer::autocomplete::ActiveTrigger,
        Vec<composer::autocomplete::Suggestion>,
    )> {
        if self.composer.autocomplete_dismissed || self.composer.inline_query.is_some() {
            return None;
        }
        let trigger = composer::autocomplete::detect_trigger(&self.composer.text)?;
        if trigger.kind == composer::autocomplete::TriggerKind::Mention {
            let users_guard = self.store.users();
            let users: Vec<&tgrs_core::model::UserRecord> = users_guard.values().collect();
            composer::autocomplete::suggestions(
                &self.composer.text,
                &users,
                &self.timeline.messages,
            )
        } else {
            composer::autocomplete::suggestions(&self.composer.text, &[], &self.timeline.messages)
        }
    }

    /// What to do with the chats at `rows` of the chat list in view, as [`Self::row_shown`]:
    /// load more chats near the end of the loaded ones, and what the last messages of other
    /// chats than before belong to.
    pub fn chats_shown(&self, rows: Range<usize>) -> impl Iterator<Item = Action> + use<> {
        let near_end = rows.end + LOAD_MORE_ROWS >= self.sidebar.chats.len();
        let more = (near_end && self.sidebar.has_more()).then_some(Action::LoadMoreChats);
        let others = self.albums.rows != rows;
        let shown = others.then_some(Action::ChatsShown(rows));
        more.into_iter().chain(shown)
    }

    /// What to do with row `index` in view: load more messages when it's near an end of the
    /// loaded ones, load its pictures, or report a newly visible sponsored message. `None` most
    /// of the time, so views can ask while they draw.
    pub fn row_shown(&self, index: usize) -> Option<Action> {
        if let Some(timeline::TimelineRow::Sponsored(slot)) = self.timeline.rows.get(index)
            && let Some(msg) = self.timeline.sponsored.get(*slot)
        {
            let chat_id = self.open_chat_id();
            if chat_id != 0
                && !self
                    .timeline
                    .viewed_sponsored
                    .contains(&(chat_id, msg.message_id))
            {
                return Some(Action::ViewSponsoredMessage {
                    chat_id,
                    message_id: msg.message_id,
                });
            }
        }
        let now = self.clock.now_instant();
        let more = |edge| self.timeline.more_from(edge, now).is_some();
        if index <= LOAD_MORE_ROWS && more(Edge::Older) {
            Some(Action::LoadMoreHistory)
        } else if index + LOAD_MORE_ROWS >= self.timeline.rows.len() && more(Edge::Newer) {
            Some(Action::LoadNewerHistory)
        } else {
            self.lacks_previews(index).map(Action::LoadPreviews)
        }
    }

    /// The message in row `index`, if pictures of it weren't asked for yet.
    fn lacks_previews(&self, index: usize) -> Option<i64> {
        let timeline::TimelineRow::Message {
            msg_index,
            album_indices,
            ..
        } = self.timeline.rows.get(index)?
        else {
            return None;
        };
        let album = album_indices.iter().chain([msg_index]);
        let mut messages = album.filter_map(|&at| self.timeline.messages.get(at));
        messages
            .find(|msg| {
                let files = self.previews_of(msg);
                files.iter().any(|(id, _)| !self.media.is_requested(*id))
            })
            .map(MessageEntry::id)
    }

    /// Persistent connection banner text when not connected, or `None` once connected.
    pub fn connection_banner(&self) -> Option<&'static str> {
        match self.connection_state {
            tgrs_client::ConnectionState::Connected => None,
            tgrs_client::ConnectionState::WaitingForNetwork => {
                Some(t!("connection-waiting-network"))
            }
            tgrs_client::ConnectionState::ConnectingToProxy => {
                Some(t!("connection-connecting-proxy"))
            }
            tgrs_client::ConnectionState::Connecting => Some(t!("connection-connecting")),
            tgrs_client::ConnectionState::Updating => Some(t!("connection-updating")),
        }
    }

    /// Whether something to look at is over the chat: what moves there stands still meanwhile.
    pub fn is_chat_covered(&self) -> bool {
        let composer = &self.composer;
        self.overlay != Overlay::None || composer.picker.open || composer.inline_query.is_some()
    }

    /// The window's title, e.g. `tgrs (3)`.
    pub fn window_title(&self) -> String {
        window_title(if self.config.unread_in_title {
            self.unread
        } else {
            0
        })
    }

    /// Whether [`Action::Confirm`] with `key` runs the next time it's asked.
    pub fn is_armed(&self, key: &str) -> bool {
        self.armed.as_deref() == Some(key)
    }

    /// The open chat, `0` when none.
    pub fn open_chat_id(&self) -> i64 {
        self.store.open_chat_id_i64()
    }

    /// The settings the session was made with.
    pub fn config(&self) -> &SessionConfig {
        &self.config
    }

    /// The QR code of the link that is shown: to sign in, or of a profile.
    pub fn qr(&self) -> Option<&Qr> {
        self.qr.as_ref()
    }

    fn follow_qr(&mut self) {
        let link = match (&self.overlay, &self.auth.prompt) {
            #[cfg(feature = "extended-profile")]
            (Overlay::ProfileQr { link }, _) => link,
            (_, AuthPrompt::QrCode { link }) => link,
            _ => {
                self.qr = None;
                return;
            }
        };
        let style = self.config.qr;
        if self.qr.as_ref().is_none_or(|qr| !qr.is_of(link, style)) {
            self.qr = Qr::new(link, style);
        }
    }

    /// Applies an action.
    pub fn update(&mut self, action: Action) -> Effects {
        self.end_status();
        let fx = self.apply(action);
        self.follow_qr();
        fx
    }

    fn apply(&mut self, action: Action) -> Effects {
        let mut fx = Effects::default();
        let armed = match &action {
            // Something happening in the background isn't a change of mind
            Action::Backend(_) | Action::TimePassed => self.armed.clone(),
            _ => self.armed.take(),
        };
        match action {
            Action::Backend(event) => {
                self.armed = armed;
                self.on_event(event, &mut fx);
            }
            Action::TimePassed => {
                self.armed = armed;
                let now = self.clock.now_instant();
                if self.auth.count_down(now) {
                    fx.send(BackendCommand::Auth(AuthAnswer::ResendCode));
                }
                for (chat_id, message_id) in self.albums.ask(now) {
                    fx.send(BackendCommand::LoadAlbum {
                        chat_id,
                        message_id,
                    });
                }
                self.timeline.pointed.time_passed(now);
            }
            Action::PointedAt(message_id, spot, is_over) => {
                self.armed = armed;
                let now = self.clock.now_instant();
                self.timeline.pointed.tell(message_id, spot, is_over, now);
            }
            // Taken above
            Action::Disarm => {}
            Action::Confirm { key, action } => {
                if armed.as_ref() == Some(&key) {
                    return self.update(*action);
                }
                match self.config.menus.confirm {
                    Confirm::Again => self.armed = Some(key),
                    Confirm::Box => self.ask(Ask::Do(action)),
                }
            }
            Action::Command(cmd) => {
                // The link was picked
                if matches!(cmd, BackendCommand::OpenUrl(_))
                    && matches!(self.overlay, Overlay::LinkPicker { .. })
                {
                    self.overlay = Overlay::None;
                }
                fx.send(cmd);
            }
            Action::SetAuthInput(text) => {
                let was_full = self.auth.fills_cells();
                self.auth.set_input(text);
                if self.auth.fills_cells() && !was_full {
                    return self.apply(Action::SubmitAuth);
                }
            }
            Action::ShakeAuthCell(cell) => self.auth.shake(Some(cell)),
            Action::SetAuthCallingCode(text) => {
                if self.auth.set_calling_code(&text) {
                    fx.focus = Some(Input::Auth);
                }
            }
            Action::SetAuthSecondary(text) => self.auth.secondary = text,
            Action::AuthStart => {
                if self.auth.details.leaves_qr {
                    fx.commands
                        .extend(self.auth.want_qr().map(BackendCommand::Auth));
                } else {
                    self.auth.start();
                    fx.focus = Some(Input::Auth);
                }
            }
            Action::AuthBack if self.auth.is_after_qr() => return self.apply(Action::UseQrLogin),
            Action::AuthBack => {
                self.auth.go_back();
                fx.set_input(Input::Auth, self.auth.input.clone());
                fx.set_input(Input::AuthCountrySearch, "");
                if self.auth.step() == auth::AuthStep::Phone {
                    fx.focus = Some(Input::Auth);
                }
            }
            Action::AuthUsePhone => {
                self.auth.show_phone();
                fx.set_input(Input::Auth, self.auth.input.clone());
                fx.focus = Some(Input::Auth);
            }
            Action::ToggleAuthCountryPicker => {
                self.auth.country_picker_open = !self.auth.country_picker_open;
                self.auth.country_query.clear();
                fx.set_input(Input::AuthCountrySearch, "");
                fx.focus = Some(if self.auth.country_picker_open {
                    Input::AuthCountrySearch
                } else {
                    Input::Auth
                });
            }
            Action::SetAuthCountryQuery(text) => self.auth.country_query = text,
            Action::PickFoundAuthCountry => {
                if let Some(found) = self.auth.found_countries().first() {
                    return self.apply(Action::PickAuthCountry(found.iso2));
                }
            }
            Action::PickAuthCountry(iso2) => {
                self.auth.pick_country(iso2);
                fx.set_input(Input::Auth, self.auth.input.clone());
                fx.set_input(Input::AuthCountrySearch, "");
                fx.focus = Some(Input::Auth);
            }
            Action::SubmitAuth => {
                if self.auth.step() == auth::AuthStep::Welcome {
                    return self.update(Action::AuthStart);
                }
                if let Some(answer) = self.auth.answer() {
                    if let AuthAnswer::Phone(ref phone) = answer {
                        self.auth.last_phone =
                            self.auth.formatted_phone().unwrap_or_else(|| phone.clone());
                        self.auth.country_picker_open = false;
                    }
                    self.auth.error = None;
                    let answer = self.auth.give(answer);
                    fx.commands.extend(answer.map(BackendCommand::Auth));
                } else if self.auth.cells().is_some() {
                    self.auth.shake(Some(self.auth.input.len()));
                } else if self.auth.is_split() {
                    // `Enter` after the calling code
                    fx.focus = Some(Input::Auth);
                }
            }
            Action::UseQrLogin => {
                fx.commands
                    .extend(self.auth.want_qr().map(BackendCommand::Auth));
            }
            Action::SignInWithPhone(phone) => {
                self.auth.error = None;
                fx.send(BackendCommand::Auth(AuthAnswer::Phone(phone)));
            }
            Action::ResendCode => {
                self.auth.error = None;
                fx.send(BackendCommand::Auth(AuthAnswer::ResendCode));
            }
            Action::SetChatFilter(text) => {
                self.sidebar.filter = text;
                self.refresh_sidebar(&mut fx);
            }
            Action::SetFolder(folder) => self.set_folder(folder, &mut fx),
            Action::StepFolder(delta) => {
                if self.auth.is_ready() {
                    let folder = self.sidebar.stepped_folder(delta);
                    self.set_folder(folder, &mut fx);
                }
            }
            Action::ToggleArchiveFolder => {
                if self.auth.is_ready() {
                    let folder = if self.sidebar.folder == ChatFolderFilter::Archived {
                        ChatFolderFilter::All
                    } else {
                        ChatFolderFilter::Archived
                    };
                    self.set_folder(folder, &mut fx);
                }
            }
            Action::FocusChatFilter => {
                if self.auth.is_ready() {
                    fx.focus = Some(Input::ChatFilter);
                }
            }
            Action::StepChat(delta) => {
                if self.auth.is_ready()
                    && let Some(id) = self.sidebar.stepped_chat(self.open_chat_id(), delta)
                {
                    self.open_chat(id, &mut fx);
                }
            }
            Action::StepMruChat(forward) => {
                if self.auth.is_ready()
                    && let Some(id) = self.sidebar.stepped_mru(self.open_chat_id(), forward)
                {
                    self.open_chat(id, &mut fx);
                }
            }
            Action::JumpEdgeChat(last) => {
                if self.auth.is_ready()
                    && let Some(id) = self.sidebar.edge_chat(self.open_chat_id(), last)
                {
                    self.open_chat(id, &mut fx);
                }
            }
            Action::SetSearchDateFilter { min_date, max_date } => {
                if let Overlay::SearchMessages { filter, .. } = &mut self.overlay {
                    filter.min_date = min_date;
                    filter.max_date = max_date;
                    self.submit_overlay(&mut fx);
                }
            }
            Action::ClearSearchFilters => {
                if let Overlay::SearchMessages { filter, .. } = &mut self.overlay {
                    *filter = tgrs_core::model::ChatSearchFilter::default();
                    self.submit_overlay(&mut fx);
                }
            }
            Action::Quit => fx.quit = true,
            Action::OpenChat(id) => self.open_chat(id, &mut fx),
            Action::OpenPinnedSlot(slot) => {
                let archived = self.sidebar.folder == ChatFolderFilter::Archived;
                if self.auth.is_ready()
                    && let Some(&id) = self.store.pinned_chat_ids(archived).get(slot)
                {
                    self.open_chat(id, &mut fx);
                }
            }
            Action::OpenSavedMessages => {
                let me = self.store.me();
                let saved = self
                    .store
                    .chat_list()
                    .into_iter()
                    .find(|c| c.kind == ChatKind::Saved || c.chat_id == me)
                    .map(|c| c.chat_id);
                if self.auth.is_ready()
                    && let Some(id) = saved
                {
                    self.open_chat(id, &mut fx);
                }
            }
            Action::ToggleForumTopics(chat_id) => {
                if self.sidebar.forum_chat_id == Some(chat_id) {
                    self.sidebar.forum_chat_id = None;
                } else if self.open_chat_id() == chat_id {
                    self.sidebar.forum_chat_id = Some(chat_id);
                    fx.send(BackendCommand::LoadTopics);
                } else {
                    self.open_chat(chat_id, &mut fx);
                }
            }
            Action::CloseForumTopics => self.sidebar.forum_chat_id = None,
            Action::SelectTopic(topic) => {
                self.layout.narrow_pane = NarrowPane::Chat;
                self.save_draft(&mut fx);
                let draft = self.store.draft(self.open_chat_id(), topic);
                self.composer.reset_for_chat(draft.clone());
                fx.set_input(Input::Composer, draft);
                self.timeline.clear_for_chat_switch();
                self.pending_replace_media = None;
                #[cfg(feature = "bot-keyboards")]
                {
                    self.dismissed_reply_keyboard_msg = None;
                }
                fx.timeline = Some(TimelineChange::Reset { len: 0 });
                if matches!(self.overlay, Overlay::Topics) {
                    self.overlay = Overlay::None;
                }
                fx.send(BackendCommand::SelectTopic(topic));
            }
            Action::MarkOpenChatRead => {
                let id = self.open_chat_id();
                if self.store.chat_state(id).is_some_and(|c| c.is_unread) {
                    fx.send(BackendCommand::Chat {
                        command: ChatCommand::ToggleRead,
                        chat_id: id,
                    });
                }
            }
            Action::Chat(op, chat_id) => self.chat_op(op, chat_id, &mut fx),
            Action::OpenMenu(menu) => self.menu = Some(menu),
            Action::CloseMenu => self.menu = None,
            Action::Message(op, message_id) => self.message_op(op, message_id, &mut fx),
            Action::LoadMoreHistory => {
                let now = self.clock.now_instant();
                if self.timeline.ask_more(Edge::Older, now) {
                    fx.send(BackendCommand::LoadMoreHistory);
                }
            }
            Action::LoadPreviews(message_id) => {
                let messages = &self.timeline.messages;
                if let Some(at) = messages.iter().position(|msg| msg.id() == message_id) {
                    let around = self.preview_window() / 2;
                    let end = messages.len().min(at + around + 1);
                    self.request_previews(at.saturating_sub(around)..end, &mut fx);
                }
            }
            Action::LoadMoreChats => {
                if self.sidebar.ask_more() {
                    let archived = self.sidebar.folder == ChatFolderFilter::Archived;
                    fx.send(BackendCommand::LoadMoreChats(archived));
                }
            }
            Action::ChatsShown(rows) => {
                self.albums.rows = rows;
                self.follow_albums();
            }
            Action::LoadNewerHistory => {
                let now = self.clock.now_instant();
                if self.timeline.ask_more(Edge::Newer, now) {
                    fx.send(BackendCommand::LoadNewerHistory);
                }
            }
            Action::ViewSponsoredMessage {
                chat_id,
                message_id,
            } => {
                if self.timeline.viewed_sponsored.insert((chat_id, message_id)) {
                    fx.send(BackendCommand::ViewSponsoredMessage {
                        chat_id,
                        message_id,
                    });
                }
            }
            Action::ClickSponsoredMessage {
                chat_id,
                message_id,
            } => {
                if let Some(msg) = self
                    .timeline
                    .sponsored
                    .iter()
                    .find(|m| m.message_id == message_id)
                {
                    fx.send(BackendCommand::ClickSponsoredMessage {
                        chat_id,
                        message_id,
                        url: msg.sponsor_url.clone(),
                    });
                }
            }
            Action::OpenSponsoredInfo {
                chat_id,
                message_id,
            } => {
                if let Some(msg) = self
                    .timeline
                    .sponsored
                    .iter()
                    .find(|m| m.message_id == message_id)
                    .cloned()
                {
                    self.overlay = Overlay::SponsoredInfo {
                        chat_id,
                        message: msg,
                    };
                }
            }
            Action::JumpTo { message_id, from } => {
                if let Some(origin) = from {
                    self.timeline.reply_returns.push(origin);
                }
                self.jump(message_id, &mut fx);
            }
            Action::JumpToChatMessage {
                chat_id,
                message_id,
            } => self.jump_to_chat_message(chat_id, message_id, &mut fx),
            Action::ScrollDownOrReturn(force_bottom) => {
                if !force_bottom && let Some(id) = self.timeline.reply_returns.pop() {
                    self.jump(id, &mut fx);
                } else {
                    self.timeline.reply_returns.clear();
                    self.timeline.highlighted = None;
                    if self.timeline.misses_newer() {
                        // The newest messages aren't loaded: start over from them
                        self.timeline.clear_for_chat_switch();
                        fx.timeline = Some(TimelineChange::Reset { len: 0 });
                        fx.send(match self.store.open_topic_id() {
                            Some(topic) => BackendCommand::SelectTopic(Some(topic)),
                            None => BackendCommand::OpenChat(self.open_chat_id()),
                        });
                    } else {
                        fx.scroll = Some(TimelineScroll::Bottom);
                    }
                }
            }
            Action::CyclePinned => self.cycle_pinned(&mut fx),
            Action::HidePinned => {
                let newest = self.store.open_chat_pinned_snapshot();
                if let Some(newest) = newest.first() {
                    self.hidden_pins.insert(self.open_chat_id(), newest.id());
                }
            }
            Action::JumpNextMention => {
                let id = self.open_chat_id();
                if id != 0 {
                    fx.send(BackendCommand::JumpNextUnreadMention(id));
                }
            }
            Action::JumpNextUnreadReaction => {
                let id = self.open_chat_id();
                if id != 0 {
                    fx.send(BackendCommand::JumpNextUnreadReaction(id));
                }
            }
            Action::ToggleSelect(id) => self.timeline.toggle_selected(id),
            Action::MessagePress {
                message_id,
                clicks,
                toggle,
            } => {
                self.menu = None;
                self.timeline.text_selection = None;
                let selecting = toggle || !self.timeline.selected.is_empty();
                if clicks == 2 && !selecting {
                    self.message_op(MessageOp::Reply, message_id, &mut fx);
                    return fx;
                }
                if selecting {
                    self.timeline.toggle_row(message_id);
                }
                self.timeline.pressed = Some(message_id);
            }
            Action::MessageDrag(id) => {
                if let Some(from) = self.timeline.pressed.filter(|&from| from != id) {
                    self.timeline.select_range(from, id);
                }
            }
            Action::MessageRelease => self.timeline.pressed = None,
            Action::MediaPress(id) if self.timeline.selected.is_empty() => {
                match self.loading_of(id) {
                    Some(file_id) => fx.send(BackendCommand::CancelTransfer(file_id)),
                    None => self.message_op(MessageOp::OpenMedia, id, &mut fx),
                }
            }
            Action::MediaPress(id) => {
                self.menu = None;
                self.timeline.toggle_row(id);
            }
            Action::ClearSelection => self.timeline.selected.clear(),
            Action::TextPress {
                message_id,
                at,
                clicks,
            } => {
                self.menu = None;
                let look = self.config.media_look();
                let message = self.timeline.message(message_id);
                let on_link = message.is_some_and(|m| body_entity_at_byte(m, look, at).is_some());
                if !self.timeline.selected.is_empty() && !on_link {
                    self.timeline.text_selection = None;
                    self.timeline.toggle_row(message_id);
                    self.timeline.pressed = Some(message_id);
                    return fx;
                }
                self.timeline.text_selection = message.map(|m| {
                    let text = text_vm(m, look).text;
                    TextSelection::press(message_id, text, at, clicks)
                });
            }
            Action::TextDrag { at } => {
                if let Some(selection) = &mut self.timeline.text_selection {
                    selection.drag(at);
                }
            }
            Action::TextRelease => {
                self.timeline.pressed = None;
                self.release_text(&mut fx);
            }
            Action::ActivateEntity(target) => self.activate_entity(target, &mut fx),
            Action::CopyCodeBlock { message_id, index } => {
                if let Some(block) = self
                    .timeline
                    .message(message_id)
                    .and_then(|m| m.code_blocks().into_iter().nth(index))
                {
                    fx.send(BackendCommand::CopyText(block.code));
                    self.set_status(t!("notice-copied", count = 1), false);
                }
            }
            Action::ToggleBlockquote { message_id, index } => {
                let key = (message_id, index);
                if !self.timeline.expanded_quotes.remove(&key) {
                    self.timeline.expanded_quotes.insert(key);
                }
            }
            Action::CopySelected => self.copy_selected(&mut fx),
            Action::ForwardSelected => {
                let selected = self.timeline.selected_messages();
                let ids: Vec<i64> = selected
                    .into_iter()
                    .filter(|m| m.can_be_forwarded())
                    .map(MessageEntry::id)
                    .collect();
                let none = ids.is_empty() && !self.timeline.selected.is_empty();
                self.timeline.selected.clear();
                if none {
                    self.set_status(t!("notice-no-forwarding"), true);
                }
                self.open_forward(ids, &mut fx);
            }
            Action::DeleteSelected(revoke) => {
                let chat_id = self.open_chat_id();
                let message_ids = self.timeline.selected_ids();
                if self.config.menus.confirm == Confirm::Box {
                    self.ask_to_delete(message_ids);
                    return fx;
                }
                self.timeline.selected.clear();
                if chat_id != 0 && !message_ids.is_empty() {
                    fx.send(BackendCommand::DeleteMessages {
                        chat_id,
                        message_ids,
                        revoke,
                    });
                }
            }
            Action::SetComposerText(text) => self.set_composer_text(text, &mut fx),
            Action::SendComposer => self.send_composer(false, &mut fx),
            Action::SendComposerSilent => {
                self.menu = None;
                self.send_composer(true, &mut fx);
            }
            #[cfg(feature = "scheduled-messages")]
            Action::StashComposer => {
                self.menu = None;
                let text = self.composer.text.trim().to_owned();
                if !text.is_empty() {
                    self.stashed.insert(
                        0,
                        tgrs_core::model::StashedMessage {
                            chat_id: self.open_chat_id(),
                            text,
                            created_at: self.clock.now_unix() as i32,
                        },
                    );
                    self.composer.text.clear();
                    fx.set_input(Input::Composer, "");
                    self.set_status(t!("stash-saved"), false);
                }
            }
            #[cfg(feature = "scheduled-messages")]
            Action::RestoreStashed(idx) => {
                if idx < self.stashed.len() {
                    let entry = self.stashed.remove(idx);
                    self.composer.text.clone_from(&entry.text);
                    fx.set_input(Input::Composer, entry.text);
                    fx.focus = Some(Input::Composer);
                    self.overlay = Overlay::None;
                    self.set_status(t!("stash-restored"), false);
                }
            }
            #[cfg(feature = "scheduled-messages")]
            Action::DeleteStashed(idx) => {
                if idx < self.stashed.len() {
                    self.stashed.remove(idx);
                }
            }
            #[cfg(feature = "bot-keyboards")]
            Action::PressInlineButton { message_id, action } => {
                let chat_id = self.open_chat_id();
                match action {
                    tgrs_core::model::InlineButtonAction::Callback(data) => {
                        if chat_id != 0 {
                            fx.send(BackendCommand::PressBotCallback {
                                chat_id,
                                message_id,
                                data,
                            });
                        }
                    }
                    tgrs_core::model::InlineButtonAction::Url(url) => {
                        fx.send(BackendCommand::OpenUrl(url));
                    }
                    tgrs_core::model::InlineButtonAction::CopyText(text) => {
                        fx.send(BackendCommand::CopyText(text));
                        self.set_status(t!("bot-copied-text"), false);
                    }
                    tgrs_core::model::InlineButtonAction::SwitchInline { query, .. } => {
                        let prefill = if query.is_empty() {
                            "@".to_owned()
                        } else {
                            format!("@{query} ")
                        };
                        self.composer.text.clone_from(&prefill);
                        fx.set_input(Input::Composer, prefill);
                        fx.focus = Some(Input::Composer);
                    }
                }
            }
            #[cfg(feature = "bot-keyboards")]
            Action::SendReplyKeyboardButton(text) => {
                let chat_id = self.open_chat_id();
                if chat_id != 0 && !text.trim().is_empty() {
                    if let Some((msg_id, one_time)) =
                        self.timeline.messages.iter().rev().find_map(|m| {
                            if let Some(tgrs_core::model::ReplyMarkup::ReplyKeyboard {
                                one_time,
                                ..
                            }) = m.reply_markup()
                            {
                                Some((m.id(), *one_time))
                            } else {
                                None
                            }
                        })
                        && one_time
                    {
                        self.dismissed_reply_keyboard_msg = Some(msg_id);
                    }
                    fx.send(BackendCommand::SendMessage {
                        text,
                        reply_to: None,
                        reply_quote: None,
                        edit_id: None,
                        silent: false,
                        link_preview: tgrs_core::model::LinkPreviewOptions::default(),
                    });
                }
            }
            #[cfg(feature = "bot-keyboards")]
            Action::BotStart => {
                if self.open_chat_id() != 0 {
                    fx.send(BackendCommand::SendMessage {
                        text: "/start".to_owned(),
                        reply_to: None,
                        reply_quote: None,
                        edit_id: None,
                        silent: false,
                        link_preview: tgrs_core::model::LinkPreviewOptions::default(),
                    });
                }
            }
            #[cfg(feature = "extended-profile")]
            Action::ToggleHidePhoneNumber => {
                self.hide_phone_number = !self.hide_phone_number;
            }
            Action::EditLastOwn => {
                let me = self.store.me();
                if let Some(msg) = self.timeline.last_own_text_message(me) {
                    let (id, text) = (msg.id(), msg.message_content_to_string());
                    self.start_edit(id, text, &mut fx);
                }
            }
            Action::CancelReplyEdit => {
                if self.composer.editing.take().is_some() {
                    // What was being written before the edit comes back
                    let draft = self.composer.saved_draft.clone();
                    self.composer.text.clone_from(&draft);
                    fx.set_input(Input::Composer, draft);
                }
                self.composer.reply_to = None;
                self.composer.reply_quote = None;
            }
            Action::SaveDraft => self.save_draft(&mut fx),
            Action::ToggleSilent => self.composer.silent = !self.composer.silent,
            Action::PickFiles => fx.send(BackendCommand::PickFiles),
            Action::PasteAttachment => fx.send(BackendCommand::PasteAttachment),
            Action::PasteIfNoText => fx.send(BackendCommand::PasteIfNoText),
            Action::DropFiles(paths) => self.ask_send_as(paths, &mut fx),
            Action::TogglePicker => {
                self.composer.picker.open = !self.composer.picker.open;
                // Each time: the recent stickers change with every one sent
                if self.composer.picker.open {
                    fx.send(BackendCommand::LoadStickerSets);
                }
            }
            Action::SetPickerTab(tab) => {
                self.composer.picker.tab = tab;
                if tab == PickerTab::Stickers && self.composer.picker.sets.is_empty() {
                    fx.send(BackendCommand::LoadStickerSets);
                }
            }
            Action::OpenStickerSet(set_id) => {
                let cached = self
                    .composer
                    .picker
                    .sets
                    .iter()
                    .find(|s| s.id == set_id && !s.stickers.is_empty())
                    .cloned();
                match cached {
                    Some(set) => self.activate_sticker_set(set, &mut fx),
                    None => {
                        // Shown at once, its stickers once they come
                        let sets = &self.composer.picker.sets;
                        self.composer.picker.active_set =
                            sets.iter().find(|s| s.id == set_id).cloned();
                        fx.send(BackendCommand::LoadStickerSet(set_id));
                    }
                }
            }
            Action::SendSticker(sticker) => {
                let chat_id = self.open_chat_id();
                self.composer.picker.open = false;
                if chat_id != 0 {
                    fx.send(BackendCommand::SendSticker {
                        sticker,
                        reply_to: self.composer.reply_to.take().map(|(id, _)| id),
                        silent: std::mem::take(&mut self.composer.silent),
                    });
                }
            }
            Action::InsertText(text) => {
                let mut value = self.composer.text.clone();
                value.push_str(&text);
                self.set_composer_text(value.clone(), &mut fx);
                fx.set_input(Input::Composer, value);
                fx.focus = Some(Input::Composer);
            }
            Action::StartGifQuery(query) => {
                let value = format!("@gif {query}");
                self.composer.picker.open = false;
                self.set_composer_text(value.clone(), &mut fx);
                fx.set_input(Input::Composer, value);
                fx.focus = Some(Input::Composer);
            }
            Action::SendInlineResult(idx) => self.send_inline_result(idx, &mut fx),
            Action::CloseInlineResults => self.composer.inline_query = None,
            Action::StepAutocomplete(delta) => {
                if let Some((_, items)) = self.composer_autocomplete()
                    && !items.is_empty()
                {
                    let len = items.len() as isize;
                    let cur = (self.composer.autocomplete_selected % items.len()) as isize;
                    self.composer.autocomplete_selected = (cur + delta).rem_euclid(len) as usize;
                }
            }
            Action::AcceptAutocomplete(index) => {
                if let Some((trigger, items)) = self.composer_autocomplete() {
                    let idx = index
                        .unwrap_or(self.composer.autocomplete_selected)
                        .min(items.len().saturating_sub(1));
                    if let Some(item) = items.get(idx) {
                        let next = composer::autocomplete::apply_suggestion(
                            &self.composer.text,
                            &trigger,
                            item,
                        );
                        self.set_composer_text(next.clone(), &mut fx);
                        fx.set_input(Input::Composer, next);
                        fx.focus = Some(Input::Composer);
                    }
                }
            }
            Action::DismissAutocomplete => self.composer.autocomplete_dismissed = true,
            Action::ToggleLinkPreviewDisabled => {
                self.composer.link_preview.is_disabled = !self.composer.link_preview.is_disabled;
            }
            Action::ToggleLinkPreviewAbove => {
                self.composer.link_preview.show_above_text =
                    !self.composer.link_preview.show_above_text;
            }
            Action::ToggleLinkPreviewSmall => {
                self.composer.link_preview.prefer_small_media =
                    !self.composer.link_preview.prefer_small_media;
            }
            Action::ToggleSendWithCtrlEnter => {
                self.config.send_with_ctrl_enter = !self.config.send_with_ctrl_enter;
            }
            Action::ToggleSendAsSpoiler => {
                if let Overlay::SendAsPrompt { has_spoiler, .. } = &mut self.overlay {
                    *has_spoiler = !*has_spoiler;
                }
            }
            Action::MoveSendAsItem { index, delta } => {
                if let Overlay::SendAsPrompt { paths, .. } = &mut self.overlay
                    && index < paths.len()
                {
                    let target =
                        (index as isize + delta).clamp(0, paths.len() as isize - 1) as usize;
                    paths.swap(index, target);
                }
            }
            Action::Open(open) => self.open(open, &mut fx),
            Action::CloseOverlay => self.overlay = Overlay::None,
            Action::CheckQuestion => {
                if let Some(question) = &mut self.question {
                    question.checked = !question.checked;
                }
            }
            Action::AnswerQuestion => self.answer(&mut fx),
            Action::CloseQuestion => self.question = None,
            Action::Dismiss => self.dismiss(&mut fx),
            Action::SetOverlayInput(text) => {
                self.overlay.set_input(text);
            }
            Action::SubmitOverlay => self.submit_overlay(&mut fx),
            Action::ToggleForwardCopy => {
                if let Overlay::ForwardPicker { send_copy, .. } = &mut self.overlay {
                    *send_copy = !*send_copy;
                }
            }
            Action::ToggleForwardDropCaptions => {
                if let Overlay::ForwardPicker { drop_captions, .. } = &mut self.overlay {
                    *drop_captions = !*drop_captions;
                }
            }
            Action::ToggleForwardComment => {
                if let Overlay::ForwardPicker {
                    include_comment, ..
                } = &mut self.overlay
                {
                    *include_comment = !*include_comment;
                }
            }
            Action::ForwardTo(to_chat_id) => {
                self.execute_forward(to_chat_id, None, &mut fx);
            }
            Action::ForwardToTopic { chat_id, topic_id } => {
                self.execute_forward(
                    chat_id,
                    Some(tgrs_core::model::MessageTopicRef::Forum(topic_id)),
                    &mut fx,
                );
            }
            Action::TogglePinSilent => {
                if let Overlay::PinConfirm { silent, .. } = &mut self.overlay {
                    *silent = !*silent;
                }
            }
            Action::TogglePinOnlyForSelf => {
                if let Overlay::PinConfirm { only_for_self, .. } = &mut self.overlay {
                    *only_for_self = !*only_for_self;
                }
            }
            Action::ConfirmPin => {
                if let Overlay::PinConfirm {
                    chat_id,
                    message_id,
                    silent,
                    only_for_self,
                } = std::mem::take(&mut self.overlay)
                {
                    fx.send(BackendCommand::PinMessage {
                        chat_id,
                        message_id,
                        pin: true,
                        silent,
                        only_for_self,
                    });
                }
            }
            Action::SendFilesAs(as_photo) => {
                if let Overlay::SendAsPrompt {
                    paths,
                    caption,
                    has_spoiler,
                } = std::mem::take(&mut self.overlay)
                    && self.open_chat_id() != 0
                {
                    let send_as = if as_photo {
                        SendAs::Photos
                    } else {
                        SendAs::Files
                    };
                    if self.composer.editing.is_none() {
                        self.composer.text.clear();
                        self.composer.saved_draft.clear();
                        fx.set_input(Input::Composer, "");
                    }
                    fx.send(BackendCommand::SendFiles {
                        paths,
                        send_as,
                        caption,
                        reply_to: self.composer.reply_to.take().map(|(id, _)| id),
                        silent: std::mem::take(&mut self.composer.silent),
                        has_spoiler,
                    });
                }
            }
            Action::SetProfileTab(filter) => {
                let paged = self.config.profile == InfoProfile::Sections;
                if let Overlay::Profile {
                    chat_id,
                    tab,
                    items,
                    loading,
                    media,
                    ..
                } = &mut self.overlay
                    && (*tab != filter || (paged && !*media))
                {
                    *media = paged;
                    *tab = filter;
                    items.clear();
                    *loading = true;
                    fx.send(BackendCommand::LoadSharedMedia {
                        chat_id: *chat_id,
                        filter,
                        from_message_id: 0,
                    });
                }
            }
            Action::CloseProfileMedia => {
                if let Overlay::Profile { media, .. } = &mut self.overlay {
                    *media = false;
                }
            }
            Action::LoadMoreSharedMedia => {
                if let Overlay::Profile {
                    chat_id,
                    tab,
                    items,
                    loading,
                    ..
                } = &mut self.overlay
                    && !*loading
                    && let Some(last) = items.last()
                {
                    *loading = true;
                    fx.send(BackendCommand::LoadSharedMedia {
                        chat_id: *chat_id,
                        filter: *tab,
                        from_message_id: last.id(),
                    });
                }
            }
            Action::EditProfileField(next) => {
                if let Overlay::EditProfile { draft, field, .. } = &mut self.overlay {
                    *field = next;
                    fx.set_input(Input::Overlay, draft.get(next));
                    fx.focus = Some(Input::Overlay);
                }
            }
            Action::PickReportOption(id) => self.send_report(id, String::new(), &mut fx),
            Action::ResizePanel { panel, width } => self.layout.set_width(panel, width),
            Action::ResetPanelSizes => self.layout.reset_widths(),
            Action::NarrowBack => {
                self.layout.narrow_pane = NarrowPane::Sidebar;
                if matches!(self.overlay, Overlay::Profile { .. }) {
                    self.overlay = Overlay::None;
                }
            }
        }
        fx
    }

    fn on_event(&mut self, event: BackendEvent, fx: &mut Effects) {
        match event {
            BackendEvent::AuthPrompt(prompt) => {
                let is_signed_out = Overlay::Settings(SettingsPage::SignedOut);
                if prompt == AuthPrompt::Ready && self.overlay == is_signed_out {
                    self.overlay = Overlay::None;
                }
                if self.auth.set_prompt(prompt) {
                    fx.set_input(Input::Auth, self.auth.input.clone());
                    fx.set_input(Input::AuthSecondary, "");
                    fx.set_input(Input::AuthCountrySearch, "");
                    fx.focus = Some(Input::Auth);
                }
                if self.auth.prompt == AuthPrompt::Login {
                    let given = self.auth.take_given();
                    fx.commands.extend(given.map(BackendCommand::Auth));
                }
            }
            BackendEvent::AuthError(message) => self.auth.refuse(message),
            BackendEvent::AuthDetails(details) => {
                if let Some(iso2) = &details.country {
                    self.auth.guess_country(iso2);
                }
                self.auth.learn(details, self.clock.now_instant());
            }
            BackendEvent::SignInNeeded(details) => {
                self.auth.needed = true;
                self.auth.learn(details, self.clock.now_instant());
            }
            BackendEvent::StoreUpdated { sidebar, timeline } => {
                if sidebar {
                    self.refresh_sidebar(fx);
                    self.refresh_draft(fx);
                }
                if let Overlay::EditProfile {
                    original, draft, ..
                } = &mut self.overlay
                    && let Some(profile) = self.store.my_profile_edit()
                    && profile != *original
                {
                    // The bio comes later than the rest: what was typed meanwhile stays
                    for field in ProfileField::ALL {
                        if draft.get(field) == original.get(field) {
                            draft.set(field, profile.get(field).to_owned());
                        }
                    }
                    *original = profile;
                    fx.set_input(Input::Overlay, self.overlay.input().unwrap_or_default());
                }
                if timeline {
                    self.refresh_timeline(fx);
                    if let Some((chat_id, message_id)) = self.timeline.pending_jump
                        && chat_id == self.open_chat_id()
                        && !self.store.is_history_loading()
                    {
                        self.timeline.pending_jump = None;
                        self.jump(message_id, fx);
                    }
                }
            }
            BackendEvent::Status(text, is_error) => self.set_status(text, is_error),
            BackendEvent::ConnectionState(state) => self.connection_state = state,
            BackendEvent::LoggedOut => {
                self.overlay = Overlay::None;
                self.menu = None;
                self.question = None;
                self.auth = AuthState::new(self.config.sign_in);
                self.timeline.clear_for_chat_switch();
                self.sidebar = SidebarState::default();
                self.albums = LastAlbums::default();
                self.composer = ComposerState::default();
                self.media = MediaState::default();
                self.pending_replace_media = None;
                self.unread = 0;
                #[cfg(feature = "scheduled-messages")]
                self.stashed.clear();
                #[cfg(feature = "bot-keyboards")]
                {
                    self.dismissed_reply_keyboard_msg = None;
                }
                self.connection_state = tgrs_client::ConnectionState::Connected;
                fx.timeline = Some(TimelineChange::Reset { len: 0 });
                fx.media_evicted = true;
                self.set_status(t!("account-signed-out"), false);
            }
            BackendEvent::FilesPicked(paths) => {
                if let Some(message_id) = self.pending_replace_media.take() {
                    if let Some(path) = paths.into_iter().next()
                        && self.open_chat_id() != 0
                    {
                        let caption = self
                            .timeline
                            .message(message_id)
                            .and_then(|m| m.caption())
                            .unwrap_or_default();
                        let send_as = if tgrs_core::model::is_photo(path.as_str()) {
                            SendAs::Photos
                        } else {
                            SendAs::Files
                        };
                        fx.send(BackendCommand::ReplaceMessageMedia {
                            chat_id: self.open_chat_id(),
                            message_id,
                            path,
                            send_as,
                            caption,
                        });
                    }
                } else {
                    self.ask_send_as(paths, fx);
                }
            }
            BackendEvent::SearchResults(found) => {
                if let Overlay::SearchMessages { results, .. } = &mut self.overlay {
                    *results = Search::Found(found);
                }
            }
            BackendEvent::GlobalSearchResults(found) => {
                if let Overlay::GlobalSearch { results, .. } = &mut self.overlay {
                    *results = Search::Found(found);
                }
            }
            BackendEvent::JumpToMessage {
                chat_id,
                message_id,
            } if chat_id == self.open_chat_id() => {
                // It answers a jump: the messages around it are loaded
                self.refresh_timeline(fx);
                self.timeline.pending_jump = None;
                match self.timeline.jump_to(message_id) {
                    Some(scroll) => fx.scroll = Some(scroll),
                    None => self.set_status(t!("notice-that-message-is-gone"), false),
                }
            }
            BackendEvent::JumpToMessage {
                chat_id,
                message_id,
            } => self.jump_to_chat_message(chat_id, message_id, fx),
            BackendEvent::PinnedLoaded(messages) => {
                if let Overlay::PinnedMessages { messages: shown } = &mut self.overlay {
                    *shown = messages;
                }
            }
            BackendEvent::ReactionsLoaded {
                chat_id,
                message_id,
                emojis: allowed,
            } => {
                // Ours first: picking one again takes it back
                let mut emojis = self.own_reactions(message_id);
                for emoji in allowed {
                    if !emojis.contains(&emoji) {
                        emojis.push(emoji);
                    }
                }
                self.overlay = Overlay::ReactionPicker {
                    chat_id,
                    message_id,
                    emojis,
                };
            }
            BackendEvent::SharedMediaLoaded {
                chat_id,
                filter,
                items: loaded,
                append,
            } => {
                if let Overlay::Profile {
                    chat_id: open,
                    tab,
                    items,
                    loading,
                    ..
                } = &mut self.overlay
                    && *open == chat_id
                    && *tab == filter
                {
                    *loading = false;
                    if append {
                        items.extend(loaded);
                    } else {
                        *items = loaded;
                    }
                    let wanted: Vec<_> = items
                        .iter()
                        .filter_map(|m| m.media().and_then(|md| md.inline_preview()))
                        .map(|f| (f.id, f.local_path.clone()))
                        .collect();
                    for (file_id, path) in wanted {
                        self.want_file(file_id, path, fx);
                    }
                }
            }
            BackendEvent::SharedMediaCounted { chat_id, counts } => {
                if let Overlay::Profile {
                    chat_id: open,
                    counts: shown,
                    ..
                } = &mut self.overlay
                    && *open == chat_id
                {
                    *shown = counts;
                }
            }
            BackendEvent::StickerSetsLoaded(sets) => {
                self.composer.picker.merge_sets(sets);
                let picker = &self.composer.picker;
                match picker.shown_set() {
                    Some(set) if set.is_loaded() => {
                        let set = set.clone();
                        self.activate_sticker_set(set, fx);
                    }
                    Some(set) => fx.send(BackendCommand::LoadStickerSet(set.id)),
                    None => self.composer.picker.active_set = None,
                }
            }
            BackendEvent::StickerSetLoaded(set) => {
                if let Some(cached) = self
                    .composer
                    .picker
                    .sets
                    .iter_mut()
                    .find(|s| s.id == set.id)
                {
                    *cached = set.clone();
                }
                // Another set may be shown by now
                if self
                    .composer
                    .picker
                    .shown_set()
                    .is_none_or(|shown| shown.id == set.id)
                {
                    self.activate_sticker_set(set, fx);
                }
            }
            // An answer that comes after its panel was closed doesn't open it again
            BackendEvent::SessionsLoaded(loaded) => {
                if let Overlay::Sessions { sessions } = &mut self.overlay {
                    *sessions = Some(loaded);
                }
            }
            BackendEvent::StorageLoaded(loaded) => {
                if let Overlay::Storage { usage } = &mut self.overlay {
                    *usage = Some(loaded);
                }
            }
            BackendEvent::BlockedLoaded(loaded) => {
                if let Overlay::BlockedList { blocked } = &mut self.overlay {
                    *blocked = Some(loaded);
                }
            }
            BackendEvent::PrivacyLoaded(loaded) => {
                if let Overlay::PrivacySettings { settings } = &mut self.overlay {
                    *settings = Some(loaded);
                }
            }
            BackendEvent::NotificationSettingsLoaded(loaded) => {
                if let Overlay::NotificationSettings { settings } = &mut self.overlay {
                    *settings = Some(loaded);
                }
            }
            BackendEvent::PanelFailed(panel) => {
                // Nothing to show, and the status says why
                let waiting = match (panel, &self.overlay) {
                    (Panel::Sessions, Overlay::Sessions { sessions }) => sessions.is_none(),
                    (Panel::Storage, Overlay::Storage { usage }) => usage.is_none(),
                    (Panel::Blocked, Overlay::BlockedList { blocked }) => blocked.is_none(),
                    (Panel::Privacy, Overlay::PrivacySettings { settings }) => settings.is_none(),
                    (Panel::Notifications, Overlay::NotificationSettings { settings }) => {
                        settings.is_none()
                    }
                    _ => false,
                };
                if waiting {
                    self.overlay = Overlay::None;
                }
            }
            BackendEvent::NoFileDialog => {
                self.set_status(t!("notice-no-file-dialog"), true);
            }
            BackendEvent::OpenChat(chat_id) => {
                if matches!(self.overlay, Overlay::FindChat { .. }) {
                    self.overlay = Overlay::None;
                }
                self.open_chat(chat_id, fx);
            }
            BackendEvent::ChatClosed(_) => {
                self.composer.reset_for_chat(String::new());
                fx.set_input(Input::Composer, "");
                self.timeline.clear_for_chat_switch();
                self.sidebar.forum_chat_id = None;
                fx.timeline = Some(TimelineChange::Reset { len: 0 });
            }
            BackendEvent::FindFailed(message) => {
                if let Overlay::FindChat { lookup, .. } = &mut self.overlay {
                    *lookup = Lookup::Failed(message);
                } else {
                    self.set_status(message, true);
                }
            }
            BackendEvent::UnreadCount(unread) => self.unread = unread,
            BackendEvent::NewSignIn(alert) => {
                let text = t!("notice-sign-in", alert = alert.text());
                self.set_status(text, true);
            }
            BackendEvent::ReportStepped(step) => {
                if let Overlay::Report { stage, comment, .. } = &mut self.overlay {
                    match ReportStage::after(step) {
                        Some(next) => {
                            if matches!(next, ReportStage::Write { .. }) {
                                comment.clear();
                                fx.set_input(Input::Overlay, "");
                                fx.focus = Some(Input::Overlay);
                            }
                            *stage = next;
                        }
                        None => self.overlay = Overlay::None,
                    }
                }
            }
            BackendEvent::ReportFailed(message) => {
                if let Overlay::Report { stage, .. } = &mut self.overlay {
                    *stage = ReportStage::Failed(message);
                }
            }
            BackendEvent::ProfileLoaded { chat_id, error } => {
                if let Some(e) = error {
                    let what = if chat_id == self.store.me() {
                        t!("notice-cant-load-your-profile")
                    } else {
                        t!("notice-no-profile")
                    };
                    self.set_status(format!("{what}: {e}"), true);
                }
            }
            BackendEvent::AlbumLoaded { chat_id, messages } => {
                self.albums.loaded(chat_id, &messages);
            }
            BackendEvent::ProfileSaved => {
                if matches!(self.overlay, Overlay::EditProfile { .. }) {
                    self.overlay = Overlay::None;
                }
                self.set_status(t!("notice-profile-saved"), false);
            }
            BackendEvent::ProfileNotSaved {
                field: bad,
                message,
            } => {
                if let Overlay::EditProfile {
                    draft,
                    field,
                    saving,
                    ..
                } = &mut self.overlay
                {
                    *saving = false;
                    *field = bad;
                    fx.set_input(Input::Overlay, draft.get(bad));
                    fx.focus = Some(Input::Overlay);
                }
                self.set_status(message, true);
            }
            BackendEvent::FileReady { file_id, path } => self.media.ready(file_id, path),
            // Its preview stays as it is
            BackendEvent::FileFailed { file_id, message } => {
                tracing::debug!(file_id, "no preview: {message}");
            }
            BackendEvent::InlineResultsLoaded(response) => {
                self.composer.inline_loaded(response);
                self.request_result_previews(fx);
            }
            BackendEvent::InlineQueryFailed {
                bot_username,
                query,
                message,
            } => self.composer.inline_failed(&bot_username, &query, message),
            #[cfg(feature = "timed-ttl")]
            BackendEvent::TtlSettingsLoaded {
                default_auto_delete_secs,
                account_ttl_days,
            } => {
                if let Overlay::TtlSettings {
                    default_auto_delete_secs: d,
                    account_ttl_days: a,
                } = &mut self.overlay
                {
                    *d = Some(default_auto_delete_secs);
                    *a = Some(account_ttl_days);
                }
            }
            #[cfg(feature = "timed-ttl")]
            BackendEvent::ReadParticipantsLoaded {
                chat_id,
                message_id,
                participants,
            } => {
                if let Overlay::ReadBy {
                    chat_id: cid,
                    message_id: mid,
                    participants: list,
                } = &mut self.overlay
                    && *cid == chat_id
                    && *mid == message_id
                {
                    *list = Some(participants);
                }
            }
            #[cfg(feature = "contacts")]
            BackendEvent::ContactsLoaded(loaded) => {
                if let Overlay::Contacts { contacts, .. } = &mut self.overlay {
                    *contacts = Some(loaded);
                }
            }
            #[cfg(feature = "scheduled-messages")]
            BackendEvent::ScheduledMessagesLoaded { chat_id, messages } => {
                if let Overlay::ScheduledMessages {
                    chat_id: cid,
                    messages: slot,
                } = &mut self.overlay
                    && *cid == chat_id
                {
                    *slot = Some(messages);
                }
            }
            #[cfg(feature = "bot-keyboards")]
            BackendEvent::BotCallbackAnswered(answer) => {
                if let Some(msg) = answer.message.filter(|s| !s.is_empty()) {
                    self.set_status(msg, answer.alert);
                }
                if let Some(url) = answer.url.filter(|s| !s.is_empty()) {
                    fx.send(BackendCommand::OpenUrl(url));
                }
            }
            #[cfg(feature = "extended-profile")]
            BackendEvent::WebSessionsLoaded(list) => {
                if let Overlay::WebSessions { sessions } = &mut self.overlay {
                    *sessions = Some(list);
                }
            }
            #[cfg(feature = "tdesktop-theme")]
            BackendEvent::CloudThemesLoaded(list) => {
                if let Overlay::CloudThemes { themes } = &mut self.overlay {
                    *themes = Some(list);
                }
            }
        }
    }

    /// Takes from a changed `theme.toml` what is the session's, and says in the status bar
    /// what became of it; the log has the whole of it.
    pub fn tell_theme(&mut self, change: &Change) {
        match change {
            Change::Theme(theme, skipped) => {
                self.config.follow(theme);
                self.auth.restyle(self.config.sign_in);
                self.follow_qr();
                for entry in skipped {
                    tracing::warn!("theme.toml: {entry}");
                }
                match skipped.first() {
                    None => self.set_status(t!("theme-applied"), false),
                    Some(first) => {
                        let count = skipped.len();
                        self.set_status(t!("theme-skipped", count = count, first = first), true);
                    }
                }
            }
            Change::Broken(why) => {
                tracing::warn!("{why}");
                let why = why.lines().next().unwrap_or_default();
                self.set_status(t!("theme-broken", why = why), true);
            }
        }
    }

    fn set_status(&mut self, text: impl Into<String>, is_error: bool) {
        let now = self.clock.now_instant();
        self.status = Some(Status {
            text: text.into(),
            is_error,
            until: self.config.status_time.map(|time| now + time),
        });
    }

    /// Takes the status away once it was shown for long enough.
    fn end_status(&mut self) {
        let now = self.clock.now_instant();
        let is_over = |status: &mut Status| status.until.is_some_and(|until| until <= now);
        self.status.take_if(is_over);
    }

    /// How long until what is shown changes although nothing happens. The frontend then runs
    /// [`Action::TimePassed`] and draws it again.
    pub fn next_change(&self) -> Option<Duration> {
        let now = self.clock.now_instant();
        let status = self.status.as_ref().and_then(|status| status.until);
        let status = status.map(|until| until.saturating_duration_since(now));
        let call = self
            .auth
            .shown_call()
            .and_then(|call| call.next_change(now));
        let others = [
            self.albums.next_change(),
            self.timeline.pointed.next_change(),
        ];
        let others = others.into_iter().flatten();
        let others = others.map(|at| at.saturating_duration_since(now));
        status.into_iter().chain(call).chain(others).min()
    }

    fn set_folder(&mut self, folder: ChatFolderFilter, fx: &mut Effects) {
        if self.config.has_click_sound && self.sidebar.folder != folder {
            fx.send(BackendCommand::PlaySound(
                crate::theme::sounds::SoundEvent::Click,
            ));
        }
        self.sidebar.folder = folder;
        self.refresh_sidebar(fx);
    }

    /// The chats in view may end with other messages than before.
    fn follow_albums(&mut self) {
        if self.config.chat_list.media != chat_list::Media::Pictures {
            return;
        }
        let chats = self.sidebar.chats.iter();
        let chats = chats
            .skip(self.albums.rows.start)
            .take(self.albums.rows.len());
        let ends = chats.filter_map(|chat| Some((chat.chat_id, chat.last_message.as_ref()?)));
        self.albums.follow(ends, self.clock.now_instant());
    }

    /// Re-reads the chat list from the store and fetches the top chats' avatars.
    fn refresh_sidebar(&mut self, fx: &mut Effects) {
        let all = if self.sidebar.folder == ChatFolderFilter::Archived {
            self.store.archived_chat_list()
        } else {
            self.store.chat_list()
        };
        self.sidebar.refresh(all);
        self.follow_albums();
        let limit = if self.config.low_memory {
            AVATARS_LOW_MEMORY
        } else {
            AVATARS
        };
        let wanted: Vec<_> = self
            .sidebar
            .chats
            .iter()
            .take(limit)
            .filter_map(|c| c.photo.as_ref())
            .map(|p| (p.id, p.local_path.clone()))
            .collect();
        for (file_id, path) in wanted {
            self.want_file(file_id, path, fx);
        }
    }

    /// Re-reads the open chat's messages and fetches the newest ones' previews.
    fn refresh_timeline(&mut self, fx: &mut Effects) {
        let tz = self.clock.time_zone();
        let layout = RowLayout {
            today: day_label_in_zone(self.clock.now_unix() as i32, &tz),
            me: self.store.me(),
            last_read_inbox: self.store.open_chat_last_read_inbox(),
            today_text: t!("notice-today").to_owned(),
            group_gap: self.config.group_gap,
            tz: Some(tz),
        };
        let messages = self.store.ordered_messages_snapshot();
        #[cfg(feature = "sponsored-messages")]
        {
            self.timeline.sponsored = self.store.open_chat_sponsored_snapshot();
        }
        #[cfg(not(feature = "sponsored-messages"))]
        {
            self.timeline.sponsored.clear();
        }
        let (change, scroll) = self.timeline.refresh(messages, &layout);
        fx.timeline = Some(change);
        if scroll.is_some() {
            fx.scroll = scroll;
        }
        let newest = self
            .timeline
            .messages
            .len()
            .saturating_sub(self.preview_window());
        self.request_previews(newest..self.timeline.messages.len(), fx);
    }

    fn preview_window(&self) -> usize {
        if self.config.low_memory {
            PREVIEW_WINDOW_LOW_MEMORY
        } else {
            PREVIEW_WINDOW
        }
    }

    /// The files `msg` is shown with that may be loaded without being asked: their numbers and
    /// where they are.
    fn previews_of(&self, msg: &MessageEntry) -> Vec<(i32, String)> {
        let mut files = Vec::new();
        if self.config.no_pictures || !self.config.media.auto_download_previews {
            return files;
        }
        let mut want = |id, path: &str| files.push((id, path.to_owned()));
        let thumb = msg.link_preview().and_then(|lp| lp.thumbnail.as_ref());
        let preview = msg.media().and_then(|m| m.inline_preview());
        for file in thumb.into_iter().chain(preview) {
            if file.downloaded_path().is_some() || self.config.media.auto_downloads(file.size) {
                want(file.id, &file.local_path);
            }
        }
        if msg.sender_id() != self.store.me()
            && let Some(photo) = self.store.sender_photo(msg.sender())
        {
            want(photo.id, &photo.local_path);
        }
        if let Some(media) = msg.media()
            && media.moves()
            && self.may_move(&media.file)
        {
            want(media.file.id, &media.file.local_path);
        }
        files
    }

    /// Whether `file`, a sticker or GIF that moves, is played by itself.
    fn may_move(&self, file: &MediaFile) -> bool {
        let is_small = file.downloaded_path().is_some() || file.size <= MOVING_MAX_BYTES;
        self.config.media.autoplay && is_small
    }

    /// The file to play in place of a still picture, once it is there.
    fn moving(&self, file: Option<&MediaFile>) -> Option<PathBuf> {
        let file = file.filter(|_| self.config.media.autoplay)?;
        self.media.path(file.id).cloned()
    }

    fn request_previews(&mut self, messages: Range<usize>, fx: &mut Effects) {
        let messages = &self.timeline.messages[messages];
        let files: Vec<_> = messages.iter().map(|msg| self.previews_of(msg)).collect();
        for (id, path) in files.into_iter().flatten() {
            self.want_file(id, path, fx);
        }
    }

    /// Fetches the pictures of the inline bot's results that are shown.
    fn request_result_previews(&mut self, fx: &mut Effects) {
        let query = self.composer.inline_query.as_ref();
        let response = query.and_then(|query| query.response.as_ref());
        let results = response.into_iter().flat_map(|response| &response.results);
        let files: Vec<_> = results
            .take(GRID_RESULTS)
            .flat_map(|result| {
                let moving = result.animation.as_ref().filter(|file| self.may_move(file));
                result.preview.iter().chain(moving)
            })
            .map(|file| (file.id, file.local_path.clone()))
            .collect();
        for (file_id, path) in files {
            self.want_file(file_id, path, fx);
        }
    }

    fn want_file(&mut self, file_id: i32, path: String, fx: &mut Effects) {
        if !self.config.no_pictures && self.media.request(file_id) {
            fx.send(BackendCommand::EnsureFileDownloaded { file_id, path });
        }
    }

    fn activate_sticker_set(&mut self, set: StickerSetEntry, fx: &mut Effects) {
        let wanted: Vec<_> = set
            .stickers
            .iter()
            .flat_map(|s| {
                let still = s.preview.as_ref().or(s.preview_fallback.as_ref());
                let moving = s.moving.as_ref().filter(|file| self.may_move(file));
                still.into_iter().chain(moving)
            })
            .map(|p| (p.id, p.local_path.clone()))
            .collect();
        for (file_id, path) in wanted {
            self.want_file(file_id, path, fx);
        }
        self.composer.picker.active_set = Some(set);
    }

    /// Keeps what's in the composer as the open chat's (or topic's) draft.
    fn save_draft(&mut self, fx: &mut Effects) {
        let chat_id = self.open_chat_id();
        let topic_id = self.store.open_topic_id();
        // An edited message's text isn't a draft
        if chat_id != 0
            && self.composer.editing.is_none()
            && self.composer.text != self.store.draft(chat_id, topic_id)
        {
            self.composer.saved_draft.clone_from(&self.composer.text);
            fx.send(BackendCommand::SaveDraft {
                chat_id,
                topic_id,
                text: self.composer.text.clone(),
            });
        }
    }

    /// Shows a draft changed on another device, unless the text was edited here.
    fn refresh_draft(&mut self, fx: &mut Effects) {
        let composer = &self.composer;
        if composer.editing.is_some() || composer.text != composer.saved_draft {
            return;
        }
        let draft = self
            .store
            .draft(self.open_chat_id(), self.store.open_topic_id());
        if draft != composer.saved_draft {
            self.composer.saved_draft.clone_from(&draft);
            self.composer.text.clone_from(&draft);
            fx.set_input(Input::Composer, draft);
        }
    }

    fn open_chat(&mut self, chat_id: i64, fx: &mut Effects) {
        if self.config.has_click_sound && chat_id != 0 && chat_id != self.open_chat_id() {
            fx.send(BackendCommand::PlaySound(
                crate::theme::sounds::SoundEvent::Click,
            ));
        }
        if chat_id != 0 {
            self.layout.narrow_pane = NarrowPane::Chat;
            self.sidebar.record_open(chat_id);
        }
        if chat_id != 0 && chat_id == self.open_chat_id() && !self.timeline.messages.is_empty() {
            // Already open: kept as it is
            self.menu = None;
            fx.focus = Some(Input::Composer);
            fx.send(BackendCommand::ViewMessages);
            return;
        }
        self.save_draft(fx);
        let draft = self.store.draft(chat_id, None);
        self.composer.reset_for_chat(draft.clone());
        fx.set_input(Input::Composer, draft);
        self.timeline.clear_for_chat_switch();
        self.menu = None;
        self.pending_replace_media = None;
        #[cfg(feature = "bot-keyboards")]
        {
            self.dismissed_reply_keyboard_msg = None;
        }
        self.sidebar.forum_chat_id = self.store.is_forum(chat_id).then_some(chat_id);
        let max = if self.config.low_memory {
            MAX_FILES_LOW_MEMORY
        } else {
            MAX_FILES
        };
        let avatars: HashSet<i32> = self
            .sidebar
            .chats
            .iter()
            .filter_map(|c| c.photo.as_ref().map(|p| p.id))
            .collect();
        fx.media_evicted = self.media.evict(max, &avatars);
        fx.timeline = Some(TimelineChange::Reset { len: 0 });
        fx.send(BackendCommand::OpenChat(chat_id));
    }

    fn jump(&mut self, message_id: i64, fx: &mut Effects) {
        match self.timeline.jump_to(message_id) {
            Some(scroll) => fx.scroll = Some(scroll),
            None => fx.send(BackendCommand::JumpToMessage(message_id)),
        }
    }

    fn jump_to_chat_message(&mut self, chat_id: i64, message_id: i64, fx: &mut Effects) {
        if chat_id == self.open_chat_id() {
            self.jump(message_id, fx);
        } else {
            self.open_chat(chat_id, fx);
            self.timeline.pending_jump = Some((chat_id, message_id));
        }
    }

    fn cycle_pinned(&mut self, fx: &mut Effects) {
        let pinned: Vec<i64> = self
            .store
            .open_chat_pinned_snapshot()
            .iter()
            .map(MessageEntry::id)
            .collect();
        if pinned.is_empty() {
            let chat_id = self.open_chat_id();
            if chat_id != 0 {
                fx.send(BackendCommand::LoadPinnedMessages);
            }
            return;
        }
        let idx = self.timeline.pinned_index % pinned.len();
        self.jump(pinned[idx], fx);
        self.timeline.pinned_index = (idx + 1) % pinned.len();
    }

    /// The selected messages as text: one message's text, or `Author: text` lines.
    pub fn selected_text(&self) -> Option<(String, usize)> {
        let selected = self.timeline.selected_messages();
        match selected.as_slice() {
            [] => None,
            [one] => Some((one.message_content_to_string(), 1)),
            many => {
                let lines: Vec<String> = many
                    .iter()
                    .map(|m| {
                        let author = self
                            .store
                            .sender_name(m.sender())
                            .unwrap_or_else(|| t!("notice-unknown").to_owned());
                        format!("{author}: {}", m.message_content_to_string())
                    })
                    .collect();
                Some((lines.join("\n"), many.len()))
            }
        }
    }

    /// The mouse button went up: a click without a drag reveals spoilers instead.
    fn release_text(&mut self, fx: &mut Effects) {
        let Some(selection) = &mut self.timeline.text_selection else {
            return;
        };
        let clicked = std::mem::take(&mut selection.dragging) && selection.selected().is_none();
        if !clicked {
            return;
        }
        let id = selection.message_id;
        let at = selection.range().start;
        self.timeline.text_selection = None;
        if let Some(msg) = self.timeline.message(id) {
            if msg.has_spoiler() && !self.timeline.revealed_spoilers.contains(&id) {
                self.timeline.revealed_spoilers.insert(id);
                return;
            }
            let look = self.config.media_look();
            if let Some(target) = body_entity_at_byte(msg, look, at) {
                self.activate_entity(target, fx);
            }
        }
    }

    fn activate_entity(&mut self, target: EntityTarget, fx: &mut Effects) {
        match target {
            EntityTarget::Url(url) => fx.send(BackendCommand::OpenUrl(url)),
            EntityTarget::Email(email) => {
                fx.send(BackendCommand::OpenUrl(format!("mailto:{email}")));
            }
            EntityTarget::Phone(phone) => {
                fx.send(BackendCommand::OpenUrl(format!("tel:{phone}")));
            }
            EntityTarget::Mention(username) => {
                let clean = username.trim_start_matches('@').to_owned();
                if !clean.is_empty() {
                    fx.send(BackendCommand::FindUsername(clean));
                }
            }
            EntityTarget::Hashtag(tag) => {
                self.overlay = Overlay::SearchMessages {
                    query: tag.clone(),
                    filter: tgrs_core::model::ChatSearchFilter::default(),
                    results: Search::Searching,
                };
                fx.set_input(Input::Overlay, tag.clone());
                fx.focus = Some(Input::Overlay);
                fx.send(BackendCommand::SearchMessages(tag));
            }
            EntityTarget::BotCommand(cmd) => {
                self.composer.text = cmd.clone();
                fx.set_input(Input::Composer, cmd);
                fx.focus = Some(Input::Composer);
            }
            EntityTarget::FormattedDate(ts) => {
                self.set_status(self.format_timestamp(ts), false);
            }
        }
    }

    fn copy_selected(&mut self, fx: &mut Effects) {
        let selection = self.timeline.text_selection.as_ref();
        if let Some(text) = selection.and_then(TextSelection::selected) {
            fx.send(BackendCommand::CopyText(text.to_owned()));
            return;
        }
        let Some((text, count)) = self.selected_text() else {
            return;
        };
        fx.send(BackendCommand::CopyText(text));
        self.timeline.selected.clear();
        self.set_status(t!("notice-copied", count = count), false);
    }

    fn execute_forward(
        &mut self,
        to_chat_id: i64,
        topic: Option<tgrs_core::model::MessageTopicRef>,
        fx: &mut Effects,
    ) {
        if let Overlay::ForwardPicker {
            from_chat_id,
            message_ids,
            send_copy,
            drop_captions,
            comment,
            include_comment,
            ..
        } = std::mem::take(&mut self.overlay)
        {
            let comment = (include_comment && !comment.trim().is_empty()).then_some(comment);
            fx.send(BackendCommand::ForwardMessages {
                to_chat_id,
                from_chat_id,
                message_ids,
                send_copy,
                drop_captions,
                topic,
                comment,
            });
        }
    }

    fn open_forward(&mut self, message_ids: Vec<i64>, fx: &mut Effects) {
        let from_chat_id = self.open_chat_id();
        if from_chat_id == 0 || message_ids.is_empty() {
            return;
        }
        let comment = if self.composer.editing.is_none() {
            self.composer.text.trim().to_owned()
        } else {
            String::new()
        };
        let include_comment = !comment.is_empty();
        self.overlay = Overlay::ForwardPicker {
            from_chat_id,
            message_ids,
            filter: String::new(),
            send_copy: false,
            drop_captions: false,
            comment,
            include_comment,
        };
        fx.set_input(Input::Overlay, "");
        fx.focus = Some(Input::Overlay);
    }

    fn ask_send_as(&mut self, paths: Vec<String>, fx: &mut Effects) {
        if paths.is_empty() {
            return;
        }
        // More files for the same message
        if let Overlay::SendAsPrompt { paths: picked, .. } = &mut self.overlay {
            picked.extend(paths);
            return;
        }
        // What was written goes with the files
        let caption = if self.composer.editing.is_none() {
            self.composer.text.trim().to_owned()
        } else {
            String::new()
        };
        fx.set_input(Input::Overlay, caption.clone());
        fx.focus = Some(Input::Overlay);
        self.overlay = Overlay::SendAsPrompt {
            paths,
            caption,
            has_spoiler: false,
        };
    }

    fn set_composer_text(&mut self, text: String, fx: &mut Effects) {
        let chat_id = self.open_chat_id();
        let typing = !text.is_empty() && text != self.composer.text;
        if typing && chat_id != 0 && self.composer.editing.is_none() {
            fx.send(BackendCommand::Typing);
        }
        if let Some(req) = self.composer.set_text(text, chat_id != 0) {
            fx.send(BackendCommand::QueryInlineBot {
                chat_id,
                bot_username: req.bot_username,
                query: req.query,
                offset: String::new(),
            });
        }
    }

    fn send_composer(&mut self, force_silent: bool, fx: &mut Effects) {
        if self.open_chat_id() == 0 {
            return;
        }
        let editing = self.composer.editing;
        let has_caption = editing
            .and_then(|id| self.timeline.message(id))
            .is_some_and(|m| m.media().is_some());
        let draft = self.composer.saved_draft.clone();
        let reply_quote = self.composer.reply_quote.take();
        let link_preview = std::mem::take(&mut self.composer.link_preview);
        if let Some((text, reply_to, edit_id)) = self.composer.take_message(has_caption) {
            // What was being written before the edit comes back
            let rest = if edit_id.is_some() {
                draft
            } else {
                String::new()
            };
            self.composer.text.clone_from(&rest);
            self.composer.saved_draft.clone_from(&rest);
            fx.set_input(Input::Composer, rest);
            let silent = force_silent || std::mem::take(&mut self.composer.silent);
            fx.send(BackendCommand::SendMessage {
                text,
                reply_to,
                reply_quote: if reply_to.is_some() && edit_id.is_none() {
                    reply_quote
                } else {
                    None
                },
                edit_id,
                silent: edit_id.is_none() && silent,
                link_preview: if edit_id.is_none() {
                    link_preview
                } else {
                    Default::default()
                },
            });
        } else {
            self.composer.reply_quote = reply_quote;
            self.composer.link_preview = link_preview;
        }
    }

    fn start_edit(&mut self, message_id: i64, text: String, fx: &mut Effects) {
        if self.composer.editing.is_none() {
            self.save_draft(fx);
            self.composer.saved_draft.clone_from(&self.composer.text);
        }
        self.composer.editing = Some(message_id);
        self.composer.reply_to = None;
        self.composer.inline_query = None;
        self.composer.text = text.clone();
        fx.set_input(Input::Composer, text);
        fx.focus = Some(Input::Composer);
    }

    fn send_inline_result(&mut self, idx: usize, fx: &mut Effects) {
        let chat_id = self.open_chat_id();
        let Some(iq) = self.composer.inline_query.as_ref() else {
            return;
        };
        let Some(response) = iq.response.as_ref() else {
            return;
        };
        let Some(result) = response.results.get(idx) else {
            return;
        };
        let cmd = BackendCommand::SendInlineResult {
            chat_id,
            query_id: response.query_id,
            result_id: result.id.clone(),
            reply_to: self.composer.reply_to.as_ref().map(|(id, _)| *id),
            silent: std::mem::take(&mut self.composer.silent),
        };
        self.composer.inline_query = None;
        self.composer.reply_to = None;
        self.composer.text.clear();
        fx.set_input(Input::Composer, "");
        if chat_id != 0 {
            fx.send(cmd);
        }
    }

    /// The emoji reactions we gave a message.
    pub fn own_reactions(&self, message_id: i64) -> Vec<String> {
        let message = self.timeline.message(message_id);
        message
            .into_iter()
            .flat_map(MessageEntry::reactions)
            .filter(|r| r.chosen && r.is_emoji())
            .map(|r| r.emoji.clone())
            .collect()
    }

    fn chat_op(&mut self, op: ChatOp, chat_id: i64, fx: &mut Effects) {
        self.menu = None;
        match op {
            ChatOp::Run(ChatCommand::Report) => self.open_report(chat_id, Vec::new(), fx),
            ChatOp::Run(command) => fx.send(BackendCommand::Chat { command, chat_id }),
            ChatOp::MovePin(up) => fx.send(BackendCommand::MovePinnedChat { chat_id, up }),
            ChatOp::Profile => self.open(Open::Profile(chat_id), fx),
            #[cfg(feature = "timed-ttl")]
            ChatOp::TimedMute => {
                self.overlay = Overlay::TimedMutePicker { chat_id };
            }
            #[cfg(feature = "timed-ttl")]
            ChatOp::MuteFor(duration) => fx.send(BackendCommand::MuteChatFor {
                chat_id,
                duration_secs: duration.seconds(),
            }),
            #[cfg(feature = "timed-ttl")]
            ChatOp::AutoDelete => {
                self.overlay = Overlay::ChatAutoDeletePicker { chat_id };
            }
        }
    }

    fn message_op(&mut self, op: MessageOp, message_id: i64, fx: &mut Effects) {
        self.menu = None;
        self.timeline.text_selection = None;
        let chat_id = self.open_chat_id();
        let msg = self.timeline.message(message_id).cloned();
        match op {
            MessageOp::Reply => {
                let quote = msg
                    .map(|m| m.pinned_strip_preview(REPLY_SNIPPET))
                    .unwrap_or_default();
                self.composer.reply_to = Some((message_id, quote));
                self.composer.reply_quote = None;
                self.composer.editing = None;
                fx.focus = Some(Input::Composer);
            }
            MessageOp::QuoteReply(text) => {
                let trimmed = text.trim();
                if trimmed.is_empty() {
                    return self.message_op(MessageOp::Reply, message_id, fx);
                }
                let position = msg
                    .as_ref()
                    .and_then(|m| {
                        let full = m.message_content_to_string();
                        full.find(trimmed)
                            .map(|b| full[..b].encode_utf16().count() as i32)
                    })
                    .unwrap_or(0);
                let quote = format!("“{}”", one_line(trimmed, REPLY_SNIPPET));
                self.composer.reply_to = Some((message_id, quote));
                self.composer.reply_quote = Some(tgrs_core::model::TextQuote {
                    text: trimmed.to_owned(),
                    position,
                });
                self.composer.editing = None;
                fx.focus = Some(Input::Composer);
            }
            MessageOp::Edit => {
                let Some(m) = msg else { return };
                if !self.can_edit(&m) {
                    return self.set_status(t!("notice-edit-not-own"), true);
                }
                // A media message's text is its caption
                let text = match m.media() {
                    Some(media) if !media.kind.has_caption() => {
                        return self.set_status(t!("notice-no-caption"), true);
                    }
                    Some(_) => m.caption().unwrap_or_default(),
                    None => m.message_content_to_string(),
                };
                self.start_edit(message_id, text, fx);
            }
            MessageOp::ReplaceMedia => {
                let Some(m) = msg else { return };
                if !self.can_edit(&m) {
                    return self.set_status(t!("notice-edit-not-own"), true);
                }
                if m.media().is_none() {
                    return self.set_status(t!("media-none"), false);
                }
                self.pending_replace_media = Some(message_id);
                fx.send(BackendCommand::PickFiles);
            }
            MessageOp::Forward if msg.as_ref().is_some_and(|m| !m.can_be_forwarded()) => {
                self.set_status(t!("notice-no-forwarding"), true);
            }
            MessageOp::Forward => self.open_forward(self.meant(message_id), fx),
            MessageOp::OpenLink => match msg.map(|m| m.links()).unwrap_or_default().as_slice() {
                [] => self.set_status(t!("notice-no-links"), true),
                [link] => fx.send(BackendCommand::OpenUrl(link.clone())),
                links => {
                    self.overlay = Overlay::LinkPicker {
                        links: links.to_vec(),
                    };
                }
            },
            MessageOp::GoToReply => match msg.as_ref().and_then(|m| self.replied_here(m)) {
                Some(reply) => {
                    self.timeline.reply_returns.push(message_id);
                    self.jump(reply, fx);
                }
                None => self.set_status(t!("notice-not-a-reply"), true),
            },
            MessageOp::TogglePin | MessageOp::PinPrompt
                if chat_id != 0 && self.config.menus.confirm == Confirm::Box =>
            {
                self.ask(if msg.is_some_and(|m| m.is_pinned()) {
                    Ask::Unpin {
                        chat_id,
                        message_id,
                    }
                } else {
                    Ask::Pin {
                        chat_id,
                        message_id,
                    }
                });
            }
            MessageOp::TogglePin => {
                if chat_id != 0 {
                    let pinned = msg.is_some_and(|m| m.is_pinned());
                    fx.send(BackendCommand::PinMessage {
                        chat_id,
                        message_id,
                        pin: !pinned,
                        silent: false,
                        only_for_self: false,
                    });
                }
            }
            MessageOp::PinPrompt => {
                if chat_id != 0 {
                    if msg.is_some_and(|m| m.is_pinned()) {
                        fx.send(BackendCommand::PinMessage {
                            chat_id,
                            message_id,
                            pin: false,
                            silent: false,
                            only_for_self: false,
                        });
                    } else {
                        self.overlay = Overlay::PinConfirm {
                            chat_id,
                            message_id,
                            silent: false,
                            only_for_self: false,
                        };
                    }
                }
            }
            MessageOp::Select => self.timeline.select_row(message_id),
            MessageOp::Copy => {
                if let Some(m) = msg {
                    fx.send(BackendCommand::CopyText(m.message_content_to_string()));
                }
            }
            MessageOp::CopyText(text) => {
                if !text.is_empty() {
                    fx.send(BackendCommand::CopyText(text));
                }
            }
            MessageOp::CopyCode => {
                if let Some(code) = msg.and_then(|m| m.code_blocks_text()) {
                    fx.send(BackendCommand::CopyText(code));
                }
            }
            MessageOp::CopyImage => {
                fx.send(BackendCommand::CopyImage(message_id));
            }
            MessageOp::CopyFilename => {
                if let Some(name) = msg.and_then(|m| m.media().map(|md| md.suggested_file_name()))
                    && !name.is_empty()
                {
                    fx.send(BackendCommand::CopyText(name));
                }
            }
            MessageOp::ShowInFolder => {
                fx.send(BackendCommand::ShowInFolder(message_id));
            }
            MessageOp::CopyLink => {
                if chat_id != 0 {
                    fx.send(BackendCommand::CopyMessageLink {
                        chat_id,
                        message_id,
                    });
                }
            }
            MessageOp::OpenMedia => fx.send(BackendCommand::OpenMedia(message_id)),
            MessageOp::SaveMedia => fx.send(BackendCommand::SaveMedia(message_id)),
            MessageOp::LoadReactions => {
                if chat_id != 0 {
                    fx.send(BackendCommand::LoadReactions {
                        chat_id,
                        message_id,
                    });
                }
            }
            MessageOp::React(emoji) => {
                self.timeline.pointed = Pointed::default();
                if matches!(self.overlay, Overlay::ReactionPicker { .. }) {
                    self.overlay = Overlay::None;
                }
                if chat_id != 0 {
                    let ours = msg.is_some_and(|m| {
                        m.reactions().iter().any(|r| r.emoji == emoji && r.chosen)
                    });
                    fx.send(BackendCommand::SetReaction {
                        chat_id,
                        message_id,
                        emoji,
                        add: !ours,
                    });
                }
            }
            MessageOp::ToggleSpoiler => {
                if !self.timeline.revealed_spoilers.remove(&message_id) {
                    self.timeline.revealed_spoilers.insert(message_id);
                }
            }
            MessageOp::Report if msg.as_ref().is_some_and(|m| self.is_own(m)) => {
                self.set_status(t!("notice-report-own"), true);
            }
            MessageOp::Report => {
                if chat_id != 0 {
                    self.open_report(chat_id, self.meant(message_id), fx);
                }
            }
            MessageOp::Delete(revoke) => {
                if chat_id != 0 {
                    fx.send(BackendCommand::DeleteMessages {
                        chat_id,
                        message_ids: self.meant(message_id),
                        revoke,
                    });
                }
            }
            MessageOp::DeletePrompt => self.ask_to_delete(self.meant(message_id)),
            #[cfg(feature = "timed-ttl")]
            MessageOp::SeenBy => {
                if chat_id != 0 {
                    self.overlay = Overlay::ReadBy {
                        chat_id,
                        message_id,
                        participants: None,
                    };
                    fx.send(BackendCommand::LoadReadParticipants {
                        chat_id,
                        message_id,
                    });
                }
            }
            #[cfg(feature = "contacts")]
            MessageOp::AddContactFromMessage => {
                if let Some(contact) = msg.as_ref().and_then(MessageEntry::contact) {
                    fx.send(BackendCommand::AddContact {
                        user_id: contact.user_id,
                        phone: contact.phone_number.clone(),
                        first_name: contact.first_name.clone(),
                        last_name: contact.last_name.clone(),
                    });
                }
            }
            #[cfg(feature = "contacts")]
            MessageOp::OpenContactChat => {
                if let Some(contact) = msg.as_ref().and_then(MessageEntry::contact)
                    && contact.user_id != 0
                {
                    self.open_chat(contact.user_id, fx);
                }
            }
        }
    }

    /// The messages that something done to `message_id` is done to: all of its album, where the
    /// theme says so.
    fn meant(&self, message_id: i64) -> Vec<i64> {
        match self.config.menus.albums {
            Albums::Part => vec![message_id],
            Albums::Whole => self.timeline.ids_of_row(message_id),
        }
    }

    /// We sent it.
    pub fn is_own(&self, message: &MessageEntry) -> bool {
        message.sender() == TdMessageSender::User(self.store.me())
    }

    /// It's ours, or a post of the open channel: those are nobody's own.
    pub fn can_edit(&self, message: &MessageEntry) -> bool {
        self.is_own(message) || self.store.open_chat_kind() == Some(ChatKind::Channel)
    }

    /// The message of the open chat that `message` replies to.
    pub fn replied_here(&self, message: &MessageEntry) -> Option<i64> {
        match message.reply_to() {
            Some(TdMessageReplyTo::Message(reply)) if reply.chat_id == self.open_chat_id() => {
                Some(reply.message_id)
            }
            _ => None,
        }
    }

    /// Runs `command` on a chat, asked twice when it can't be undone.
    pub fn chat_command(chat_id: i64, command: ChatCommand) -> Action {
        let action = Action::Chat(ChatOp::Run(command), chat_id);
        if command.needs_confirmation() {
            Action::Confirm {
                key: format!("chat-{chat_id}-{command:?}"),
                action: Box::new(action),
            }
        } else {
            action
        }
    }

    fn open_report(&mut self, chat_id: i64, message_ids: Vec<i64>, fx: &mut Effects) {
        self.overlay = Overlay::Report {
            chat_id,
            message_ids,
            stage: ReportStage::Sending,
            comment: String::new(),
        };
        self.send_report(String::new(), String::new(), fx);
    }

    /// Sends the next step of the open report and waits for Telegram's answer.
    fn send_report(&mut self, option_id: String, text: String, fx: &mut Effects) {
        if let Overlay::Report {
            chat_id,
            message_ids,
            stage,
            ..
        } = &mut self.overlay
        {
            *stage = ReportStage::Sending;
            fx.send(BackendCommand::Report(ReportRequest {
                chat_id: *chat_id,
                message_ids: message_ids.clone(),
                option_id,
                text,
            }));
        }
    }

    fn open(&mut self, open: Open, fx: &mut Effects) {
        if self.config.has_click_sound {
            fx.send(BackendCommand::PlaySound(
                crate::theme::sounds::SoundEvent::Click,
            ));
        }
        let chat_id = self.open_chat_id();
        self.menu = None;
        match open {
            Open::MainMenu => {
                self.overlay = if matches!(self.overlay, Overlay::MainMenu) {
                    Overlay::None
                } else {
                    Overlay::MainMenu
                };
            }
            Open::Settings(page) => {
                self.overlay = Overlay::Settings(page);
            }
            Open::SearchMessages => {
                if !self.auth.is_ready() || chat_id == 0 {
                    return;
                }
                self.overlay = Overlay::SearchMessages {
                    query: String::new(),
                    filter: tgrs_core::model::ChatSearchFilter::default(),
                    results: Search::Typing,
                };
                fx.set_input(Input::Overlay, "");
                fx.focus = Some(Input::Overlay);
            }
            Open::GlobalSearch => {
                self.overlay = Overlay::GlobalSearch {
                    query: String::new(),
                    results: Search::Typing,
                };
                fx.set_input(Input::Overlay, "");
                fx.focus = Some(Input::Overlay);
            }
            Open::PinnedMessages => {
                if chat_id != 0 {
                    self.overlay = Overlay::PinnedMessages {
                        messages: self.store.open_chat_pinned_snapshot(),
                    };
                    fx.send(BackendCommand::LoadPinnedMessages);
                }
            }
            Open::Topics => {
                if chat_id != 0 {
                    self.overlay = Overlay::Topics;
                    fx.send(BackendCommand::LoadTopics);
                }
            }
            Open::Profile(id) if matches!(self.overlay, Overlay::Profile { chat_id, .. } if chat_id == id) =>
            {
                self.overlay = Overlay::None;
            }
            Open::Profile(id) => {
                let filter = SharedMediaFilter::Photos;
                self.overlay = Overlay::Profile {
                    chat_id: id,
                    tab: filter,
                    items: Vec::new(),
                    loading: true,
                    counts: Vec::new(),
                    media: false,
                };
                fx.send(BackendCommand::LoadProfile(id));
                fx.send(match self.config.profile {
                    InfoProfile::Fields => BackendCommand::LoadSharedMedia {
                        chat_id: id,
                        filter,
                        from_message_id: 0,
                    },
                    InfoProfile::Sections => BackendCommand::CountSharedMedia(id),
                });
            }
            Open::EditProfile => {
                let me = self.store.me();
                let profile = self.store.my_profile_edit().unwrap_or_default();
                fx.set_input(Input::Overlay, profile.first_name.clone());
                fx.focus = Some(Input::Overlay);
                self.overlay = Overlay::EditProfile {
                    original: profile.clone(),
                    draft: profile,
                    field: ProfileField::FirstName,
                    saving: false,
                };
                fx.send(BackendCommand::LoadProfile(me));
            }
            Open::Sessions => {
                self.overlay = Overlay::Sessions { sessions: None };
                fx.send(BackendCommand::LoadSessions);
            }
            Open::Storage => {
                self.overlay = Overlay::Storage { usage: None };
                fx.send(BackendCommand::LoadStorage);
            }
            Open::Downloads => self.overlay = Overlay::Downloads,
            Open::BlockedList => {
                self.overlay = Overlay::BlockedList { blocked: None };
                fx.send(BackendCommand::LoadBlocked);
            }
            Open::Privacy => {
                self.overlay = Overlay::PrivacySettings { settings: None };
                fx.send(BackendCommand::LoadPrivacy);
            }
            #[cfg(feature = "timed-ttl")]
            Open::TtlSettings => {
                self.overlay = Overlay::TtlSettings {
                    default_auto_delete_secs: None,
                    account_ttl_days: None,
                };
                fx.send(BackendCommand::LoadTtlSettings);
            }
            #[cfg(feature = "contacts")]
            Open::Contacts => {
                self.overlay = Overlay::Contacts {
                    filter: String::new(),
                    contacts: None,
                };
                fx.set_input(Input::Overlay, "");
                fx.focus = Some(Input::Overlay);
                fx.send(BackendCommand::LoadContacts);
            }
            #[cfg(feature = "contacts")]
            Open::AddContact => {
                self.overlay = Overlay::AddContact {
                    query: String::new(),
                };
                fx.set_input(Input::Overlay, "");
                fx.focus = Some(Input::Overlay);
            }
            #[cfg(feature = "scheduled-messages")]
            Open::SchedulePrompt => {
                let text = self.composer.text.trim().to_owned();
                if chat_id != 0 && !text.is_empty() {
                    self.overlay = Overlay::SchedulePrompt {
                        chat_id,
                        text,
                        input: String::new(),
                    };
                    fx.set_input(Input::Overlay, "");
                    fx.focus = Some(Input::Overlay);
                }
            }
            #[cfg(feature = "scheduled-messages")]
            Open::ScheduledMessages => {
                if chat_id != 0 {
                    self.overlay = Overlay::ScheduledMessages {
                        chat_id,
                        messages: None,
                    };
                    fx.send(BackendCommand::LoadScheduledMessages(chat_id));
                }
            }
            #[cfg(feature = "scheduled-messages")]
            Open::Stash => {
                self.overlay = Overlay::Stash;
            }
            #[cfg(feature = "extended-profile")]
            Open::WebSessions => {
                self.overlay = Overlay::WebSessions { sessions: None };
                fx.send(BackendCommand::LoadWebSessions);
            }
            #[cfg(feature = "extended-profile")]
            Open::ProfileQr(target_chat_id) => {
                let tz = self.clock.time_zone();
                let link = self
                    .store
                    .profile(target_chat_id, self.today(), &tz)
                    .and_then(|p| p.usernames.first().cloned())
                    .map(|u| format!("https://t.me/{u}"))
                    .unwrap_or_else(|| format!("tg://user?id={target_chat_id}"));
                self.overlay = Overlay::ProfileQr { link };
            }
            #[cfg(feature = "extended-profile")]
            Open::ExtendedProfileEditor => {
                let tz = self.clock.time_zone();
                let current = self
                    .store
                    .profile(self.store.me(), self.today(), &tz)
                    .and_then(|p| p.birthdate)
                    .unwrap_or_default();
                fx.set_input(Input::Overlay, current.clone());
                fx.focus = Some(Input::Overlay);
                self.overlay = Overlay::ExtendedProfileEditor { birthday: current };
            }
            #[cfg(feature = "tdesktop-theme")]
            Open::CloudThemes => {
                self.overlay = Overlay::CloudThemes { themes: None };
                fx.send(BackendCommand::LoadCloudThemes);
            }
            #[cfg(feature = "tdesktop-theme")]
            Open::CloudThemeEditor(existing) => {
                let (editing, seed) = match existing {
                    Some((id, hash, text)) => (Some((id, hash)), text),
                    None => (None, String::new()),
                };
                fx.set_input(Input::Overlay, seed.clone());
                fx.focus = Some(Input::Overlay);
                self.overlay = Overlay::CloudThemeEditor {
                    editing,
                    draft_input: seed,
                };
            }
            #[cfg(feature = "tdesktop-theme")]
            Open::ImportTdesktopTheme => {
                self.overlay = Overlay::ImportTdesktopTheme {
                    path: String::new(),
                };
                fx.set_input(Input::Overlay, "");
                fx.focus = Some(Input::Overlay);
            }
            Open::NotificationSettings(chat) => {
                self.overlay = Overlay::NotificationSettings { settings: None };
                fx.send(BackendCommand::LoadNotificationSettings(chat));
            }
            Open::FindChat => {
                self.overlay = Overlay::FindChat {
                    query: String::new(),
                    lookup: Lookup::Typing,
                };
                fx.set_input(Input::Overlay, "");
                fx.focus = Some(Input::Overlay);
            }
            Open::CommandGuide => self.overlay = Overlay::CommandGuide,
        }
    }

    fn dismiss(&mut self, fx: &mut Effects) {
        self.pending_replace_media = None;
        if self.question.take().is_some() || self.menu.take().is_some() {
        } else if self.auth.country_picker_open {
            self.update_into(Action::ToggleAuthCountryPicker, fx);
        } else if !self.overlay.is_none() {
            self.overlay = Overlay::None;
        } else if self.composer.picker.open {
            self.composer.picker.open = false;
        } else if self.composer_autocomplete().is_some() {
            self.composer.autocomplete_dismissed = true;
        } else if self.composer.inline_query.take().is_some()
            || self.timeline.text_selection.take().is_some()
        {
        } else if !self.timeline.selected.is_empty() {
            self.timeline.selected.clear();
        } else if self.composer.reply_to.is_some() || self.composer.editing.is_some() {
            self.update_into(Action::CancelReplyEdit, fx);
        } else if self.sidebar.forum_chat_id.take().is_some() {
        }
    }

    fn update_into(&mut self, action: Action, fx: &mut Effects) {
        let more = self.update(action);
        fx.commands.extend(more.commands);
        fx.inputs.extend(more.inputs);
        fx.scroll = more.scroll.or(fx.scroll);
        fx.timeline = more.timeline.or(fx.timeline);
        fx.focus = more.focus.or(fx.focus);
        fx.media_evicted |= more.media_evicted;
        fx.quit |= more.quit;
    }

    fn submit_overlay(&mut self, fx: &mut Effects) {
        match &mut self.overlay {
            Overlay::SearchMessages {
                query,
                filter,
                results,
            } => {
                let raw = query.trim().to_owned();
                let (clean_q, from_hint, parsed_min, parsed_max) =
                    tgrs_core::model::parse_search_tokens(&raw);
                let mut effective = filter.clone();
                if let Some(min) = parsed_min {
                    effective.min_date = Some(min);
                }
                if let Some(max) = parsed_max {
                    effective.max_date = Some(max);
                }
                let sender_hint = from_hint;
                let can_run = !clean_q.is_empty() || !effective.is_empty() || sender_hint.is_some();
                if can_run {
                    let resolved_sender = sender_hint
                        .as_deref()
                        .and_then(|hint| resolve_sender_hint_in_store(&self.store, hint));
                    if let Some(hint) = sender_hint.as_deref()
                        && resolved_sender.is_none()
                    {
                        let msg = format!("Unknown sender `{hint}`");
                        self.set_status(msg, true);
                        return;
                    }
                    *results = Search::Searching;
                    if let Some(sid) = resolved_sender {
                        effective.sender_id = Some(sid);
                    }
                    if effective.is_empty() {
                        fx.send(BackendCommand::SearchMessages(clean_q));
                    } else {
                        fx.send(BackendCommand::SearchMessagesFiltered {
                            query: clean_q,
                            filter: effective,
                        });
                    }
                }
            }
            Overlay::GlobalSearch { query, results } => {
                let q = query.trim().to_owned();
                if !q.is_empty() {
                    *results = Search::Searching;
                    fx.send(BackendCommand::SearchGlobalMessages(q));
                }
            }
            Overlay::FindChat { lookup, .. } if *lookup == Lookup::Searching => {}
            Overlay::FindChat { query, .. } => {
                let lookup = match parse_username(query) {
                    Some(name) => {
                        fx.send(BackendCommand::FindUsername(name));
                        Lookup::Searching
                    }
                    None => Lookup::Failed(invalid_username().to_owned()),
                };
                if let Overlay::FindChat { lookup: shown, .. } = &mut self.overlay {
                    *shown = lookup;
                }
            }
            Overlay::EditProfile { .. } => self.save_profile(fx),
            Overlay::Report {
                stage:
                    ReportStage::Write {
                        option_id,
                        optional,
                    },
                comment,
                ..
            } => {
                let text = comment.trim().to_owned();
                if *optional || !text.is_empty() {
                    let option_id = option_id.clone();
                    self.send_report(option_id, text, fx);
                }
            }
            Overlay::SendAsPrompt { paths, .. } => {
                let as_photos = paths.iter().any(crate::photo::can_send_as_photo);
                self.update_into(Action::SendFilesAs(as_photos), fx);
            }
            #[cfg(feature = "contacts")]
            Overlay::AddContact { query } => {
                let raw = query.clone();
                if let Some((first_name, last_name, phone)) =
                    tgrs_core::model::parse_add_contact_input(&raw)
                {
                    self.overlay = Overlay::Contacts {
                        filter: String::new(),
                        contacts: None,
                    };
                    fx.set_input(Input::Overlay, "");
                    fx.send(BackendCommand::AddContact {
                        user_id: 0,
                        phone,
                        first_name,
                        last_name,
                    });
                } else {
                    self.set_status(t!("contacts-invalid-input"), true);
                }
            }
            #[cfg(feature = "scheduled-messages")]
            Overlay::SchedulePrompt {
                chat_id,
                text,
                input,
            } => {
                let cid = *chat_id;
                let msg_text = text.clone();
                let raw = input.clone();
                if let Some(spec) =
                    tgrs_core::model::parse_schedule_input(&raw, self.clock.now_unix())
                {
                    self.overlay = Overlay::None;
                    self.composer.text.clear();
                    fx.set_input(Input::Composer, "");
                    fx.send(BackendCommand::SendScheduledMessage {
                        chat_id: cid,
                        text: msg_text,
                        spec,
                    });
                } else {
                    self.set_status(t!("schedule-invalid-input"), true);
                }
            }
            #[cfg(feature = "extended-profile")]
            Overlay::ExtendedProfileEditor { birthday } => {
                let raw = birthday.trim().to_owned();
                if raw.is_empty() {
                    fx.send(BackendCommand::UpdateBirthday(None));
                } else if let Some(parsed) = tgrs_core::model::parse_birthdate(&raw) {
                    fx.send(BackendCommand::UpdateBirthday(Some(parsed)));
                } else {
                    self.set_status(t!("extended-profile-invalid-birthday"), true);
                }
            }
            #[cfg(feature = "tdesktop-theme")]
            Overlay::CloudThemeEditor {
                editing,
                draft_input,
            } => {
                let target = *editing;
                let raw = draft_input.clone();
                if let Some(draft) = tgrs_core::model::parse_cloud_theme_draft(&raw) {
                    self.overlay = Overlay::CloudThemes { themes: None };
                    fx.set_input(Input::Overlay, "");
                    match target {
                        Some((id, access_hash)) => {
                            fx.send(BackendCommand::UpdateCloudTheme {
                                id,
                                access_hash,
                                draft,
                            });
                        }
                        None => fx.send(BackendCommand::CreateCloudTheme(draft)),
                    }
                } else {
                    self.set_status(t!("cloud-theme-invalid-draft"), true);
                }
            }
            #[cfg(feature = "tdesktop-theme")]
            Overlay::ImportTdesktopTheme { path } => {
                let trimmed = path.trim().to_owned();
                if !trimmed.is_empty() {
                    self.overlay = Overlay::None;
                    fx.set_input(Input::Overlay, "");
                    fx.send(BackendCommand::ImportTdesktopTheme(trimmed));
                }
            }
            _ => {}
        }
    }

    /// Saves every field that changed, unless something can't be saved.
    fn save_profile(&mut self, fx: &mut Effects) {
        let Overlay::EditProfile {
            original,
            draft,
            field,
            saving,
        } = &mut self.overlay
        else {
            return;
        };
        if *saving {
            return;
        }
        if let Some((bad, problem)) = draft.problem() {
            *field = bad;
            fx.set_input(Input::Overlay, draft.get(bad));
            fx.focus = Some(Input::Overlay);
            self.set_status(problem, true);
            return;
        }
        let changes = draft.changes(original);
        if changes.is_empty() {
            self.overlay = Overlay::None;
            return;
        }
        *saving = true;
        fx.send(BackendCommand::SaveProfile(changes));
    }
}

#[cfg(test)]
mod tests;
