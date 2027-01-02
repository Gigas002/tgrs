use std::path::Path;
use tgrs_i18n::t;

use super::td_enums::{TdMessageReplyTo, TdMessageSender};
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};

/// Converts a unix timestamp into `tz` without consulting any system clock.
pub fn time_in_zone(timestamp: i32, tz: &TimeZone) -> ZonedDateTime {
    Timestamp::from_second(i64::from(timestamp))
        .unwrap_or(Timestamp::UNIX_EPOCH)
        .to_zoned_datetime(tz.clone())
}

/// Formats a unix timestamp for display in `tz` as seen on `today`:
/// `HH:MM` today, `Yesterday HH:MM`, otherwise the date.
pub fn format_timestamp_at(timestamp: i32, today: Date, tz: &TimeZone) -> String {
    format_timestamp_on(&time_in_zone(timestamp, tz), today)
}

/// [`format_timestamp_at`] for an already-converted [`ZonedDateTime`].
pub fn format_timestamp_on(time: &ZonedDateTime, today: Date) -> String {
    let format = if time.date() == today {
        "%H:%M"
    } else if today
        .yesterday()
        .is_ok_and(|yesterday| time.date() == yesterday)
    {
        t!("message-yesterday-format")
    } else {
        "%Y-%m-%d %H:%M"
    };
    time.strftime(format).to_string()
}

/// Formats a unix timestamp for a list row in `tz` as seen on `today`:
/// `HH:MM` today, the weekday within the last week, otherwise the date.
pub fn format_short_timestamp_at(timestamp: i32, today: Date, tz: &TimeZone) -> String {
    format_short_timestamp_on(&time_in_zone(timestamp, tz), today)
}

/// [`format_short_timestamp_at`] for an already-converted [`ZonedDateTime`].
pub fn format_short_timestamp_on(time: &ZonedDateTime, today: Date) -> String {
    let format = match time.date().duration_until(today).as_hours() / 24 {
        0 => "%H:%M",
        1..=6 => "%a",
        _ => "%Y-%m-%d",
    };
    time.strftime(format).to_string()
}

fn path_file_basename(path: &str) -> Option<String> {
    if path.is_empty() {
        return None;
    }
    Path::new(path).file_name()?.to_str().map(String::from)
}

/// Presentation-independent text attributes derived from TDLib text entities.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct TextStyle {
    /// Bold.
    pub bold: bool,
    /// Italic.
    pub italic: bool,
    /// Underlined.
    pub underline: bool,
    /// Struck through.
    pub strikethrough: bool,
    /// Quotes.
    pub dim: bool,
    /// Inline code and pre-formatted blocks.
    pub code: bool,
    /// URLs, text links, e-mail addresses and phone numbers.
    pub link: bool,
    /// `@username` and mentions of users without one.
    pub mention: bool,
    /// Spoiler text hidden until clicked/revealed.
    pub spoiler: bool,
}

impl TextStyle {
    /// Bold text.
    pub const BOLD: Self = Self {
        bold: true,
        ..Self::PLAIN
    };
    /// Italic text.
    pub const ITALIC: Self = Self {
        italic: true,
        ..Self::PLAIN
    };
    /// Underlined text.
    pub const UNDERLINE: Self = Self {
        underline: true,
        ..Self::PLAIN
    };
    /// Strikethrough text.
    pub const STRIKETHROUGH: Self = Self {
        strikethrough: true,
        ..Self::PLAIN
    };
    /// Dimmed text (e.g. spoilers).
    pub const DIM: Self = Self {
        dim: true,
        ..Self::PLAIN
    };
    /// Monospace / code text.
    pub const CODE: Self = Self {
        code: true,
        ..Self::PLAIN
    };
    /// Hyperlink text.
    pub const LINK: Self = Self {
        link: true,
        ..Self::PLAIN
    };
    /// Mention or hashtag text.
    pub const MENTION: Self = Self {
        mention: true,
        ..Self::PLAIN
    };
    /// Hidden spoiler text.
    pub const SPOILER: Self = Self {
        spoiler: true,
        ..Self::PLAIN
    };
    /// Plain, unstyled text.
    pub const PLAIN: Self = Self {
        bold: false,
        italic: false,
        underline: false,
        strikethrough: false,
        dim: false,
        code: false,
        link: false,
        mention: false,
        spoiler: false,
    };

    /// Combines two overlapping styles by OR-ing each formatting flag.
    pub const fn merge(self, other: Self) -> Self {
        Self {
            bold: self.bold || other.bold,
            italic: self.italic || other.italic,
            underline: self.underline || other.underline,
            strikethrough: self.strikethrough || other.strikethrough,
            dim: self.dim || other.dim,
            code: self.code || other.code,
            link: self.link || other.link,
            mention: self.mention || other.mention,
            spoiler: self.spoiler || other.spoiler,
        }
    }
}

/// Interactive target attached to an inline entity span inside message text.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum EntityTarget {
    /// Open an external `http://` / `https://` / `tg://` URL.
    Url(String),
    /// Open a `mailto:` email address.
    Email(String),
    /// Open a `tel:` phone number.
    Phone(String),
    /// Open/lookup a `@username` mention (stored without leading `@`).
    Mention(String),
    /// Search for a `#hashtag` in the current chat (stored with leading `#`).
    Hashtag(String),
    /// Trigger or insert a `/bot_command` (stored with leading `/`).
    BotCommand(String),
    /// Display a formatted timestamp (`MessageEntityFormattedDate` / `TextEntityType::DateTime`).
    FormattedDate(i32),
}

/// A fenced code block extracted from a message's spans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeBlock {
    /// Declared language identifier (empty when untyped `Pre`).
    pub language: String,
    /// Raw source code body (trimmed of surrounding separator newlines).
    pub code: String,
}

/// A blockquote segment extracted from a message's spans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockquoteBlock {
    /// Quote text content.
    pub text: String,
    /// Whether Telegram marked this blockquote as collapsible/expandable.
    pub expandable: bool,
}

/// A run of text with one style. Content may contain newlines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextSpan {
    /// The text.
    pub text: String,
    /// Its style.
    pub style: TextStyle,
    /// Where a link points, when it isn't the text itself (text links).
    pub url: Option<String>,
    /// Clickable entity target (link, mention, hashtag, bot command, formatted date).
    pub target: Option<EntityTarget>,
    /// Fenced code block language (`Some("")` for untyped `Pre`, `Some("rust")` for `PreCode`,
    /// `None` for inline code or non-code spans).
    pub code_language: Option<String>,
    /// Whether a blockquote (`style.dim`) is collapsible/expandable.
    pub quote_expandable: bool,
}

impl TextSpan {
    /// Unstyled `text`.
    pub fn plain(text: impl Into<String>) -> Self {
        Self::styled(text, TextStyle::default())
    }

    /// `text` with `style`.
    pub fn styled(text: impl Into<String>, style: TextStyle) -> Self {
        Self {
            text: text.into(),
            style,
            url: None,
            target: None,
            code_language: None,
            quote_expandable: false,
        }
    }

    /// The address this span links to, if it's a link.
    pub fn link_target(&self) -> Option<&str> {
        if !self.style.link {
            return None;
        }
        Some(self.url.as_deref().unwrap_or(&self.text))
    }

    /// Returns the interactive [`EntityTarget`] for this span, falling back to `link_target()`.
    pub fn interactive_target(&self) -> Option<EntityTarget> {
        if let Some(target) = &self.target {
            return Some(target.clone());
        }
        self.link_target()
            .map(|url| EntityTarget::Url(url.to_owned()))
    }
}

/// One logical line of message content.
pub type TextLine = Vec<TextSpan>;

/// What kind of file a [`Media`] attachment is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MediaKind {
    /// A photo.
    Photo,
    /// A video.
    Video,
    /// GIF-like animation (TDLib usually stores these as MP4).
    Animation,
    /// A music file.
    Audio,
    /// A voice message.
    Voice,
    /// Round video message.
    VideoNote,
    /// A sticker.
    Sticker,
    /// Any other file.
    #[default]
    Document,
}

impl MediaKind {
    /// Whether messages of this kind have a caption: every kind but
    /// stickers and round video messages.
    pub fn has_caption(self) -> bool {
        !matches!(self, Self::Sticker | Self::VideoNote)
    }

    /// Human-readable name, e.g. for popup titles.
    pub fn label(self) -> &'static str {
        match self {
            Self::Photo => t!("message-photo"),
            Self::Video => t!("message-video"),
            Self::Animation => t!("message-gif"),
            Self::Audio => t!("message-audio"),
            Self::Voice => t!("message-voice-message"),
            Self::VideoNote => t!("message-video-message"),
            Self::Sticker => t!("message-sticker"),
            Self::Document => t!("message-file"),
        }
    }

    /// What stands in place of self-destructing media, which tgrs neither shows nor saves.
    pub fn self_destructing_label(self) -> &'static str {
        match self {
            Self::Photo => t!("message-self-destructing-photo"),
            Self::Video => t!("message-self-destructing-video"),
            Self::VideoNote => t!("message-self-destructing-video-message"),
            Self::Voice => t!("message-self-destructing-voice-message"),
            Self::Animation | Self::Audio | Self::Sticker | Self::Document => {
                t!("message-self-destructing-file")
            }
        }
    }
}

/// A TDLib file: its id and, once downloaded, where it lives on disk.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MediaFile {
    /// TDLib's file id.
    pub id: i32,
    /// Local path; empty or partial until TDLib finished downloading.
    pub local_path: String,
    /// Whether the download finished.
    pub is_downloaded: bool,
    /// Size in bytes, 0 when unknown.
    pub size: i64,
}

impl MediaFile {
    /// The local path reported as completely downloaded (pure metadata; no filesystem IO).
    pub fn downloaded_path(&self) -> Option<&str> {
        (self.is_downloaded && !self.local_path.is_empty()).then_some(self.local_path.as_str())
    }
}

/// The file attached to a message.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Media {
    /// What kind of file it is.
    pub kind: MediaKind,
    /// The file.
    pub file: MediaFile,
    /// Original file name; may be empty (photos, voice messages, ...).
    pub file_name: String,
    /// The file's MIME type; may be empty.
    pub mime_type: String,
    /// Playback length in seconds; 0 for still media.
    pub duration_secs: i32,
    /// Intrinsic media width in pixels (0 when unknown).
    pub width: i32,
    /// Intrinsic media height in pixels (0 when unknown).
    pub height: i32,
    /// Inline base64-encoded JPEG minithumbnail from TDLib, if present.
    pub minithumbnail: Option<String>,
    /// A still image (JPEG, PNG, WebP or GIF) that represents the media, if any.
    /// For photos and static stickers this is the file itself.
    pub preview: Option<MediaFile>,
    /// A smaller version of [`Self::preview`] for showing in the chat, when
    /// Telegram has one (photos come in several sizes).
    pub thumbnail: Option<MediaFile>,
    /// What there is to hear, if it tells.
    pub sound: Option<Box<Sound>>,
}

/// What is known of a song or a voice message.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Sound {
    /// What a song calls itself: `Performer – Title`, or what there is of it; may be empty.
    pub title: String,
    /// How loud a voice message is from its beginning to its end, each from 0 to 31; may be
    /// empty.
    pub waveform: Vec<u8>,
}

impl Sound {
    /// A song of a `performer`, either may be empty.
    pub fn song(performer: &str, title: &str) -> Self {
        let title = match (performer.is_empty(), title.is_empty()) {
            (false, false) => format!("{performer} – {title}"),
            (true, _) => title.to_owned(),
            (_, true) => performer.to_owned(),
        };
        Self {
            title,
            ..Self::default()
        }
    }

    /// A voice message with a waveform as Telegram sends it: 5 bits each, the lowest first.
    pub fn voice(waveform: &[u8]) -> Self {
        let byte = |at: usize| u16::from(waveform.get(at).copied().unwrap_or(0));
        let values = (0..waveform.len() * 8 / 5).map(|at| {
            let bit = at * 5;
            let bytes = byte(bit / 8) | byte(bit / 8 + 1) << 8;
            (bytes >> (bit % 8) & 31) as u8
        });
        Self {
            waveform: values.collect(),
            ..Self::default()
        }
    }

    /// It, unless nothing is known.
    pub fn known(self) -> Option<Box<Self>> {
        (self != Self::default()).then(|| Box::new(self))
    }
}

impl Media {
    /// How loud a voice message is, see [`Sound::waveform`]; empty if it isn't known.
    pub fn waveform(&self) -> &[u8] {
        self.sound.as_ref().map_or(&[], |sound| &sound.waveform)
    }

    /// What a song calls itself; empty for anything else.
    pub fn title(&self) -> &str {
        self.sound.as_ref().map_or("", |sound| &sound.title)
    }

    /// The image to show in the chat: the thumbnail, else the preview.
    pub fn inline_preview(&self) -> Option<&MediaFile> {
        self.thumbnail.as_ref().or(self.preview.as_ref())
    }

    /// Whether its file is one that moves by itself in the chat: a GIF, or a sticker that is
    /// animated or a video.
    pub fn moves(&self) -> bool {
        match self.kind {
            MediaKind::Animation => true,
            MediaKind::Sticker => ["application/x-tgsticker", "video/webm"]
                .iter()
                .any(|moving| self.mime_type.eq_ignore_ascii_case(moving)),
            _ => false,
        }
    }

    /// A file name to save the media under: the original name, else one
    /// derived from the kind, file id and MIME type.
    pub fn suggested_file_name(&self) -> String {
        if !self.file_name.is_empty() {
            return self.file_name.clone();
        }
        if let Some(name) = path_file_basename(&self.file.local_path) {
            return name;
        }
        let stem = match self.kind {
            _ if !self.title().is_empty() => self.title(),
            MediaKind::Photo => "photo",
            MediaKind::Video => "video",
            MediaKind::Animation => "animation",
            MediaKind::Audio => "audio",
            MediaKind::Voice => "voice",
            MediaKind::VideoNote => "video_note",
            MediaKind::Sticker => "sticker",
            MediaKind::Document => "file",
        };
        let extension = match self.kind {
            MediaKind::Photo => Some("jpg"),
            MediaKind::Voice => Some("ogg"),
            MediaKind::VideoNote => Some("mp4"),
            _ => extension_for_mime(&self.mime_type),
        };
        match extension {
            Some(extension) => format!("{stem}_{}.{extension}", self.file.id),
            None => format!("{stem}_{}", self.file.id),
        }
    }

    /// What it is called: a song's title, a file's name, or what kind of media it is.
    pub fn name(&self) -> &str {
        match self.kind {
            _ if !self.title().is_empty() => self.title(),
            MediaKind::Audio | MediaKind::Document if !self.file_name.is_empty() => &self.file_name,
            kind => kind.label(),
        }
    }

    /// One-line description for the chat, e.g. `🎥 Video (0:12)`.
    pub fn summary(&self) -> String {
        let icon = match self.kind {
            MediaKind::Photo => "📷",
            MediaKind::Video => "🎥",
            MediaKind::Animation => "🎞️",
            MediaKind::Audio => "🎵",
            MediaKind::Voice => "🎤",
            MediaKind::VideoNote => "⏺️",
            MediaKind::Sticker => "🎨",
            MediaKind::Document => "📄",
        };
        let mut summary = format!("{icon} {}", self.name());
        if self.duration_secs > 0 {
            summary.push_str(&format!(" ({})", format_duration(self.duration_secs)));
        } else if self.kind == MediaKind::Document && self.file.size > 0 {
            summary.push_str(&format!(" ({})", format_size(self.file.size)));
        }
        summary
    }
}

/// `m:ss`, or `h:mm:ss` from one hour.
pub fn format_duration(secs: i32) -> String {
    let secs = secs.max(0);
    let (h, m, s) = (secs / 3600, secs % 3600 / 60, secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// Byte count with a binary unit, e.g. `1.5 MiB`.
pub fn format_size(bytes: i64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let clamped = bytes.max(0);
    let mut value = clamped as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{clamped} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn extension_for_mime(mime_type: &str) -> Option<&'static str> {
    Some(match mime_type {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/webp" => "webp",
        "image/gif" => "gif",
        "video/mp4" => "mp4",
        "video/webm" => "webm",
        "video/quicktime" => "mov",
        "audio/mpeg" => "mp3",
        "audio/ogg" => "ogg",
        "audio/mp4" | "audio/x-m4a" => "m4a",
        "audio/flac" | "audio/x-flac" => "flac",
        "application/pdf" => "pdf",
        "application/zip" => "zip",
        _ => return None,
    })
}

/// One reaction under a message, with how many added it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reaction {
    /// The emoji, or [`Reaction::CUSTOM`] / [`Reaction::PAID`] for reactions
    /// that aren't plain emoji.
    pub emoji: String,
    /// How many people reacted with it.
    pub count: i32,
    /// Whether the current user added it.
    pub chosen: bool,
}

impl Reaction {
    /// Shown for custom emoji reactions, which only Telegram can draw.
    pub const CUSTOM: &'static str = "✦";
    /// Shown for paid (star) reactions.
    pub const PAID: &'static str = "⭐";

    /// Whether the user can add or remove this reaction by its emoji.
    pub fn is_emoji(&self) -> bool {
        self.emoji != Self::CUSTOM && self.emoji != Self::PAID
    }
}

#[allow(clippy::large_enum_variant)]
/// What kind of content a message holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessageContentType {
    /// Text only.
    Text,
    /// A file.
    Media(Media),
    /// Something tgrs doesn't show (a poll, a location, ...).
    Other,
}

/// Category filter for the in-chat Shared Media browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SharedMediaFilter {
    /// Photos (`SearchMessagesFilter::Photo`).
    Photos,
    /// Videos (`SearchMessagesFilter::Video`).
    Videos,
    /// Documents / files (`SearchMessagesFilter::Document`).
    Files,
    /// Shared URLs / links (`SearchMessagesFilter::Url`).
    Links,
    /// Audio / music (`SearchMessagesFilter::Audio`).
    Music,
    /// Voice notes (`SearchMessagesFilter::VoiceNote`).
    Voice,
    /// GIFs / animations (`SearchMessagesFilter::Animation`).
    Gifs,
}

impl SharedMediaFilter {
    /// All shared media tabs in Telegram Desktop order.
    pub const ALL: [Self; 7] = [
        Self::Photos,
        Self::Videos,
        Self::Files,
        Self::Links,
        Self::Music,
        Self::Voice,
        Self::Gifs,
    ];

    /// Short tab label for the UI.
    pub fn label(self) -> &'static str {
        match self {
            Self::Photos => t!("message-photos"),
            Self::Videos => t!("message-videos"),
            Self::Files => t!("message-files"),
            Self::Links => t!("message-links"),
            Self::Music => t!("message-music"),
            Self::Voice => t!("message-voice"),
            Self::Gifs => t!("message-gifs"),
        }
    }

    /// Whether `message` is one of these.
    pub fn takes(self, message: &MessageEntry) -> bool {
        let kind = match self {
            Self::Links => return !message.links().is_empty(),
            Self::Photos => MediaKind::Photo,
            Self::Videos => MediaKind::Video,
            Self::Files => MediaKind::Document,
            Self::Music => MediaKind::Audio,
            Self::Voice => MediaKind::Voice,
            Self::Gifs => MediaKind::Animation,
        };
        message.media().is_some_and(|media| media.kind == kind)
    }
}

/// How many messages of each kind a chat has.
pub type MediaCounts = Vec<(SharedMediaFilter, i32)>;

/// `text` without line breaks and other runs of spaces, cut to `max_chars`.
pub fn one_line(text: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    let line = words.join(" ");
    if line.chars().count() <= max_chars {
        return line;
    }
    let cut: String = line.chars().take(max_chars.saturating_sub(1)).collect();
    format!("{cut}…")
}

/// Rich link preview card attached to a text message (from TDLib `linkPreview`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkPreview {
    /// Target URL to open on click.
    pub url: String,
    /// Site name (e.g. `"GitHub"`, `"YouTube"`).
    pub site_name: String,
    /// Page / article title.
    pub title: String,
    /// Short plain-text description snippet.
    pub description: String,
    /// Optional preview thumbnail / photo file.
    pub thumbnail: Option<MediaFile>,
    /// Whether Telegram recommends showing a large full-width preview image.
    pub show_large_media: bool,
}

/// Who originally authored a forwarded message (from TDLib `MessageForwardInfo::origin`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ForwardOrigin {
    /// Forwarded from a known Telegram user.
    User(i64),
    /// Forwarded from a user whose profile is hidden by privacy settings.
    HiddenUser(String),
    /// Forwarded on behalf of a group/chat.
    Chat {
        /// Originating chat ID.
        chat_id: i64,
        /// Optional author signature.
        signature: String,
    },
    /// Forwarded from a channel post.
    Channel {
        /// Originating channel chat ID.
        chat_id: i64,
        /// Optional author signature.
        signature: String,
    },
}

/// Bounded navigation stack remembering where the user jumped from when clicking
/// a reply quote, pinned strip, or search hit (`tdesktop` `CornerButtons::pushReplyReturn`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReplyReturnStack {
    entries: Vec<i64>,
}

impl ReplyReturnStack {
    const MAX_DEPTH: usize = 32;

    /// Records a message ID to return to when clicking the `↓` corner button.
    pub fn push(&mut self, message_id: i64) {
        if message_id == 0 || self.entries.last().copied() == Some(message_id) {
            return;
        }
        if self.entries.len() >= Self::MAX_DEPTH {
            self.entries.remove(0);
        }
        self.entries.push(message_id);
    }

    /// Pops the most recent return target, if any.
    pub fn pop(&mut self) -> Option<i64> {
        self.entries.pop()
    }

    /// Clears all pending return targets (e.g. on chat switch or Ctrl+Click `↓`).
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Whether there are no saved return positions.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Optional sender and date range filters for in-chat message search.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChatSearchFilter {
    /// Restrict results to messages sent by this user/chat id.
    pub sender_id: Option<i64>,
    /// Inclusive lower bound timestamp (Unix seconds).
    pub min_date: Option<i32>,
    /// Inclusive upper bound timestamp (Unix seconds).
    pub max_date: Option<i32>,
}

impl ChatSearchFilter {
    /// True when no sender or date filter is set.
    pub fn is_empty(&self) -> bool {
        self.sender_id.is_none() && self.min_date.is_none() && self.max_date.is_none()
    }

    /// True if `entry` satisfies all configured sender/date constraints.
    pub fn matches(&self, entry: &MessageEntry) -> bool {
        if let Some(sender_id) = self.sender_id
            && entry.sender_id() != sender_id
        {
            return false;
        }
        if let Some(min_date) = self.min_date
            && entry.timestamp() < min_date
        {
            return false;
        }
        if let Some(max_date) = self.max_date
            && entry.timestamp() > max_date
        {
            return false;
        }
        true
    }
}

/// Parses inline search prefixes (`from:<user>`, `after:YYYY-MM-DD`, `before:YYYY-MM-DD`,
/// `on:YYYY-MM-DD`) out of a raw search query, returning `(clean_query, from_hint, min_date, max_date)`.
pub fn parse_search_tokens(raw: &str) -> (String, Option<String>, Option<i32>, Option<i32>) {
    let mut query_parts = Vec::new();
    let mut from_hint = None;
    let mut min_date = None;
    let mut max_date = None;
    for token in raw.split_whitespace() {
        if let Some(who) = token.strip_prefix("from:") {
            let trimmed = who.trim_start_matches('@').trim();
            if !trimmed.is_empty() {
                from_hint = Some(trimmed.to_owned());
                continue;
            }
        } else if let Some(d) = token.strip_prefix("after:") {
            if let Some((start, _)) = parse_iso_day_bounds(d) {
                min_date = Some(start);
                continue;
            }
        } else if let Some(d) = token.strip_prefix("before:") {
            if let Some((_, end)) = parse_iso_day_bounds(d) {
                max_date = Some(end);
                continue;
            }
        } else if let Some(d) = token.strip_prefix("on:")
            && let Some((start, end)) = parse_iso_day_bounds(d)
        {
            min_date = Some(start);
            max_date = Some(end);
            continue;
        }
        query_parts.push(token);
    }
    (query_parts.join(" "), from_hint, min_date, max_date)
}

fn parse_iso_day_bounds(input: &str) -> Option<(i32, i32)> {
    let date: jiff::civil::Date = input.parse().ok()?;
    let start = jiff::tz::Offset::UTC
        .to_timestamp(date.at(0, 0, 0, 0))
        .ok()?;
    let end = jiff::tz::Offset::UTC
        .to_timestamp(date.at(23, 59, 59, 0))
        .ok()?;
    Some((
        i32::try_from(start.as_second()).ok()?,
        i32::try_from(end.as_second()).ok()?,
    ))
}

/// One message hit returned by a cross-chat global message search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalSearchHit {
    /// Chat containing the matched message.
    pub chat_id: i64,
    /// Human-readable chat title at the time of search.
    pub chat_title: String,
    /// Matched message entry.
    pub message: MessageEntry,
}

/// A message as tgrs keeps it: TDLib data reduced to what the client shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageEntry {
    id: i64,
    sender_id: TdMessageSender,
    content: Vec<TextLine>,
    content_type: MessageContentType,
    link_preview: Option<Box<LinkPreview>>,
    forward_origin: Option<ForwardOrigin>,
    reply_to: Option<TdMessageReplyTo>,
    timestamp: i32,
    is_edited: bool,
    is_pinned: bool,
    /// A voice or round video message that nobody it was sent to has played.
    is_unheard: bool,
    reactions: Vec<Reaction>,
    /// False for protected content, which can't be forwarded or saved.
    can_be_forwarded: bool,
    /// When the chat's auto-delete timer deletes it, in unix time.
    expires_at: Option<i32>,
    /// Shared Telegram grouped media album identifier (`grouped_id` / `media_album_id`), if any.
    media_album_id: Option<i64>,
    /// Shared contact card attached to this message, if any.
    contact: Option<Box<super::contact::MessageContact>>,
    /// Bot inline or reply keyboard attached to this message, if any.
    reply_markup: Option<Box<super::bot::ReplyMarkup>>,
}

impl MessageEntry {
    /// A plain text message, e.g. for previews and tests.
    pub fn plain(id: i64, sender_id: TdMessageSender, text: &str, timestamp: i32) -> Self {
        Self {
            id,
            sender_id,
            content: vec![vec![TextSpan::plain(text)]],
            content_type: MessageContentType::Text,
            link_preview: None,
            forward_origin: None,
            reply_to: None,
            timestamp,
            is_edited: false,
            is_pinned: false,
            is_unheard: false,
            reactions: Vec::new(),
            can_be_forwarded: true,
            expires_at: None,
            media_album_id: None,
            contact: None,
            reply_markup: None,
        }
    }

    /// A message with formatted text, e.g. for tests.
    pub fn formatted(
        id: i64,
        sender_id: TdMessageSender,
        content: Vec<TextLine>,
        timestamp: i32,
    ) -> Self {
        Self {
            content,
            ..Self::plain(id, sender_id, "", timestamp)
        }
    }

    /// A media message without caption, e.g. for tests.
    pub fn with_media(id: i64, sender_id: TdMessageSender, media: Media, timestamp: i32) -> Self {
        Self {
            id,
            sender_id,
            content: single_line(media.summary()),
            content_type: MessageContentType::Media(media),
            link_preview: None,
            forward_origin: None,
            reply_to: None,
            timestamp,
            is_edited: false,
            is_pinned: false,
            is_unheard: false,
            reactions: Vec::new(),
            can_be_forwarded: true,
            expires_at: None,
            media_album_id: None,
            contact: None,
            reply_markup: None,
        }
    }

    /// Attaches a shared contact card to this message entry.
    pub fn with_contact(mut self, contact: Option<super::contact::MessageContact>) -> Self {
        self.contact = contact.map(Box::new);
        self
    }

    /// Shared contact card attached to this message, if any.
    pub fn contact(&self) -> Option<&super::contact::MessageContact> {
        self.contact.as_deref()
    }

    /// Attaches a bot inline or reply keyboard markup to this message entry.
    pub fn with_reply_markup(mut self, markup: Option<super::bot::ReplyMarkup>) -> Self {
        self.reply_markup = markup.map(Box::new);
        self
    }

    /// Bot inline or reply keyboard markup attached to this message, if any.
    pub fn reply_markup(&self) -> Option<&super::bot::ReplyMarkup> {
        self.reply_markup.as_deref()
    }

    /// Attaches a grouped media album identifier (`grouped_id` / `media_album_id`).
    pub fn with_media_album_id(mut self, media_album_id: Option<i64>) -> Self {
        self.media_album_id = media_album_id.filter(|&id| id != 0);
        self
    }

    /// Grouped media album identifier, when this message belongs to a multi-item album.
    pub fn media_album_id(&self) -> Option<i64> {
        self.media_album_id
    }

    /// Attaches a forward origin header to this message entry.
    pub fn with_forward_origin(mut self, origin: Option<ForwardOrigin>) -> Self {
        self.forward_origin = origin;
        self
    }

    /// Forward origin if this message was forwarded.
    pub fn forward_origin(&self) -> Option<&ForwardOrigin> {
        self.forward_origin.as_ref()
    }

    /// Sets when the chat's auto-delete timer deletes the message, in unix time.
    pub fn with_expires_at(mut self, expires_at: Option<i32>) -> Self {
        self.expires_at = expires_at;
        self
    }

    /// When the chat's auto-delete timer deletes the message, in unix time.
    pub fn expires_at(&self) -> Option<i32> {
        self.expires_at
    }

    /// The message's id.
    pub fn id(&self) -> i64 {
        self.id
    }

    /// Who sent it.
    pub fn sender(&self) -> TdMessageSender {
        self.sender_id
    }

    /// The id of the user or chat that sent it.
    pub fn sender_id(&self) -> i64 {
        match self.sender_id {
            TdMessageSender::User(user_id) => user_id,
            TdMessageSender::Chat(chat_id) => chat_id,
        }
    }

    /// The text, line by line.
    pub fn content(&self) -> &[TextLine] {
        &self.content
    }

    /// What it holds besides text.
    pub fn content_type(&self) -> &MessageContentType {
        &self.content_type
    }

    /// Rich link preview card attached to this message, if any.
    pub fn link_preview(&self) -> Option<&LinkPreview> {
        self.link_preview.as_deref()
    }

    /// What it replies to.
    pub fn reply_to(&self) -> Option<&TdMessageReplyTo> {
        self.reply_to.as_ref()
    }

    /// Unix timestamp of the message.
    pub fn timestamp(&self) -> i32 {
        self.timestamp
    }

    /// Whether it was edited.
    pub fn is_edited(&self) -> bool {
        self.is_edited
    }

    /// The text, without styles.
    pub fn message_content_to_string(&self) -> String {
        self.content
            .iter()
            .map(|line| line.iter().map(|s| s.text.as_str()).collect::<String>())
            .collect::<Vec<String>>()
            .join("\n")
    }

    /// The caption of a media message, without the media's summary line;
    /// None for other messages.
    pub fn caption(&self) -> Option<String> {
        self.media()?;
        Some(
            self.content
                .iter()
                .skip(1)
                .map(|line| line.iter().map(|s| s.text.as_str()).collect::<String>())
                .collect::<Vec<String>>()
                .join("\n"),
        )
    }

    /// Whether the message can be forwarded; protected content can't.
    pub fn can_be_forwarded(&self) -> bool {
        self.can_be_forwarded
    }

    /// Marks the message as protected content or not, e.g. for tests.
    pub fn set_can_be_forwarded(&mut self, can_be_forwarded: bool) {
        self.can_be_forwarded = can_be_forwarded;
    }

    /// Whether it is pinned.
    pub fn is_pinned(&self) -> bool {
        self.is_pinned
    }

    /// Whether it is a voice or round video message that nobody it was sent to has played.
    pub fn is_unheard(&self) -> bool {
        self.is_unheard
    }

    /// Its reactions.
    pub fn reactions(&self) -> &[Reaction] {
        &self.reactions
    }

    /// Addresses the message links to, in order and without repeats.
    pub fn links(&self) -> Vec<String> {
        let mut links: Vec<String> = Vec::new();
        for target in self
            .content
            .iter()
            .flatten()
            .filter_map(TextSpan::link_target)
        {
            if !links.iter().any(|link| link == target) {
                links.push(target.to_owned());
            }
        }
        links
    }

    /// True if any text span in the message carries a Telegram spoiler entity.
    pub fn has_spoiler(&self) -> bool {
        self.content.iter().flatten().any(|span| span.style.spoiler)
    }

    /// Returns the interactive [`EntityTarget`] at `byte_offset` inside the joined message
    /// text (`lines` joined by `\n`), matching [`MessageEntry::message_content_to_string`].
    pub fn entity_at_byte(&self, byte_offset: usize) -> Option<EntityTarget> {
        let mut cursor = 0usize;
        for (i, line) in self.content.iter().enumerate() {
            if i > 0 {
                cursor += 1;
            }
            for span in line {
                let end = cursor + span.text.len();
                if byte_offset >= cursor && byte_offset < end {
                    return span.interactive_target();
                }
                cursor = end;
            }
        }
        None
    }

    /// Returns fenced code blocks (`Pre` / `PreCode`) in order, with their declared language.
    pub fn code_blocks(&self) -> Vec<CodeBlock> {
        self.content
            .iter()
            .flatten()
            .filter_map(|span| {
                let language = span.code_language.as_ref()?;
                let code = span.text.trim_matches('\n');
                if code.is_empty() {
                    return None;
                }
                Some(CodeBlock {
                    language: language.clone(),
                    code: code.to_owned(),
                })
            })
            .collect()
    }

    /// Returns blockquote segments (`style.dim`) in order, including whether each is collapsible.
    pub fn blockquotes(&self) -> Vec<BlockquoteBlock> {
        self.content
            .iter()
            .flatten()
            .filter_map(|span| {
                if !span.style.dim {
                    return None;
                }
                let text = span.text.trim();
                if text.is_empty() {
                    return None;
                }
                Some(BlockquoteBlock {
                    text: text.to_owned(),
                    expandable: span.quote_expandable,
                })
            })
            .collect()
    }

    /// Returns the combined text of all inline code / pre-formatted code spans
    /// in this message, or `None` if there are no code spans.
    pub fn code_blocks_text(&self) -> Option<String> {
        let parts: Vec<&str> = self
            .content
            .iter()
            .flatten()
            .filter(|span| span.style.code)
            .map(|span| span.text.trim())
            .filter(|s| !s.is_empty())
            .collect();
        (!parts.is_empty()).then(|| parts.join("\n"))
    }

    /// The attached file, if the message has one.
    pub fn media(&self) -> Option<&Media> {
        match &self.content_type {
            MessageContentType::Media(media) => Some(media),
            _ => None,
        }
    }

    /// One-line preview for the pinned strip (handles media where `message_content_to_string` is empty).
    pub fn pinned_strip_preview(&self, max_chars: usize) -> String {
        let text = one_line(&self.message_content_to_string(), max_chars);
        if !text.is_empty() {
            return text;
        }
        match self.content_type() {
            MessageContentType::Media(media) => one_line(&media.summary(), max_chars),
            MessageContentType::Text => t!("message-empty").to_string(),
            MessageContentType::Other => t!("message-attachment").to_string(),
        }
    }

    /// Replaces the content, after an edit.
    /// Replaces the message's content lines, content type, and link preview.
    pub fn set_parsed_content(
        &mut self,
        content: Vec<TextLine>,
        content_type: MessageContentType,
        link_preview: Option<Box<LinkPreview>>,
    ) {
        self.content = content;
        self.content_type = content_type;
        self.link_preview = link_preview;
    }

    /// Constructs a [`MessageEntry`] from its already-parsed domain parts.
    #[allow(clippy::too_many_arguments)]
    pub fn from_parts(
        id: i64,
        sender_id: TdMessageSender,
        content: Vec<TextLine>,
        content_type: MessageContentType,
        link_preview: Option<Box<LinkPreview>>,
        reply_to: Option<TdMessageReplyTo>,
        timestamp: i32,
        is_edited: bool,
        is_pinned: bool,
        reactions: Vec<Reaction>,
        can_be_forwarded: bool,
    ) -> Self {
        Self {
            id,
            sender_id,
            content,
            content_type,
            link_preview,
            forward_origin: None,
            reply_to,
            timestamp,
            is_edited,
            is_pinned,
            is_unheard: false,
            reactions,
            can_be_forwarded,
            expires_at: None,
            media_album_id: None,
            contact: None,
            reply_markup: None,
        }
    }

    /// Marks it edited or not.
    pub fn set_is_edited(&mut self, is_edited: bool) {
        self.is_edited = is_edited;
    }

    /// Makes it a reply, or not.
    pub fn set_reply_to(&mut self, reply_to: Option<TdMessageReplyTo>) {
        self.reply_to = reply_to;
    }

    /// Marks it pinned or not.
    pub fn set_is_pinned(&mut self, is_pinned: bool) {
        self.is_pinned = is_pinned;
    }

    /// Marks a voice or round video message as one that nobody it was sent to has played, or not.
    /// Other messages stay as they are.
    pub fn with_unheard(mut self, is_unheard: bool) -> Self {
        let kind = self.media().map(|media| media.kind);
        let is_heard = matches!(kind, Some(MediaKind::Voice | MediaKind::VideoNote));
        self.is_unheard = is_unheard && is_heard;
        self
    }

    /// Someone it was sent to has played it. Says whether that wasn't known.
    pub fn hear(&mut self) -> bool {
        std::mem::take(&mut self.is_unheard)
    }

    /// Replaces the message's reactions.
    pub fn set_reactions(&mut self, reactions: Vec<Reaction>) {
        self.reactions = reactions;
    }

    /// Sets the reactions directly, e.g. for tests.
    pub fn with_reactions(mut self, reactions: Vec<Reaction>) -> Self {
        self.reactions = reactions;
        self
    }
}

fn single_line(text: impl Into<String>) -> Vec<TextLine> {
    vec![vec![TextSpan::plain(text)]]
}

#[cfg(test)]
mod tests;
