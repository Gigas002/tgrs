//! One message of the timeline as drawn: the sender, the reply and forward headers, the
//! media, the formatted text, the link card, reactions and the time line.

pub mod album;
pub mod beside;
mod emoji;
pub mod file;
pub mod picture;
mod time;

use std::{collections::HashMap, ops::Range, path::PathBuf};
use tgrs_assets::Icon;
use tgrs_i18n::t;

#[cfg(feature = "bot-keyboards")]
use tgrs_core::model::InlineButtonAction;
use tgrs_core::{
    model::{
        Media, MediaKind, MessageContentType, MessageEntry, ReplyMarkup, TdMessageReplyTo,
        TdMessageSender, TextStyle, Transfer, TransferState,
    },
    syntax::{SyntaxSpan, highlight_code},
};

use self::{beside::Corners, file::FileVm};
use super::{ReadMark, amounts, color_seed, ellipsize, initials};
use crate::{
    session::{Session, text_selection::TextSelection},
    theme::chat::{Bare, BotButtons, Files, Loading, MediaPlace, Selection, SenderNames},
};

/// Characters of a replied-to message shown in the reply header.
const REPLY_SNIPPET: usize = 48;
/// Characters of a link preview's description.
const LINK_DESCRIPTION: usize = 180;
/// Characters of a bare link shown under the text.
const BARE_LINK: usize = 48;

/// A styled stretch of a message's text; `range` is in bytes of [`TextVm::text`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextRun {
    /// Bytes of the text it covers.
    pub range: Range<usize>,
    /// How it looks.
    pub style: TextStyle,
}

/// A message's text with its formatting.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextVm {
    /// The whole text, lines joined with `\n`.
    pub text: String,
    /// The styled stretches (plain text has none).
    pub runs: Vec<TextRun>,
}

/// The header of a reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplyVm {
    /// The replied-to message, when it is a message (a click jumps to it).
    pub target: Option<i64>,
    /// Who wrote it (or `Reply`, `Story`).
    pub sender: String,
    /// Seeds the colour of who wrote it, when that is known.
    pub sender_seed: Option<i64>,
    /// What it says, shortened (or the quoted excerpt when [`Self::is_quote`] is true).
    pub text: String,
    /// Whether `text` is an explicit partial quote selected by the sender.
    pub is_quote: bool,
}

/// The picture or file of a message.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaVm {
    /// What it is.
    pub kind: MediaKind,
    /// The downloaded preview to draw.
    pub image: Option<PathBuf>,
    /// The downloaded sticker or GIF, to be played in its place, if it is one that moves and
    /// the user wants that.
    pub moving: Option<PathBuf>,
    /// The base64 JPEG minithumbnail to draw while the preview isn't there.
    pub minithumbnail: Option<String>,
    /// The box to draw the picture in, in logical pixels.
    pub size: (f32, f32),
    /// Its own width and height in pixels; 0 if they aren't known.
    pub pixels: (i32, i32),
    /// `0:12, 1.2 MiB` for a video, the size only while it isn't downloaded, and never for a round
    /// one.
    pub length: Option<String>,
    /// Nobody has played this voice or round video message: a dot is after how long it is.
    pub is_unheard: bool,
    /// A sticker.
    pub is_sticker: bool,
    /// It is drawn without a bubble: a sticker or a round video message whose picture is there.
    pub is_bare: bool,
    /// `Photo · name.jpg (1.2 MB)`, when the media shows as a file row instead of a picture.
    pub file_label: Option<String>,
    /// The same as a circle with its name, where the theme asks for that.
    pub file: Option<FileVm>,
    /// How much of it is there, from 0 to 1, while it is being loaded and the theme shows that in
    /// the message. A press stops it then.
    pub loading: Option<f32>,
    /// A click opens it with the default application (anything but stickers and GIFs).
    pub opens_externally: bool,
}

impl MediaVm {
    /// What is in the circle on its picture, if there is one: it plays a video, or stops to load
    /// it.
    pub fn button(&self) -> Option<Icon> {
        if self.loading.is_some() {
            return Some(Icon::Close);
        }
        let is_video = matches!(self.kind, MediaKind::Video | MediaKind::VideoNote);
        is_video.then_some(Icon::Play)
    }

    /// What a press on its name does.
    pub fn press(&self) -> &'static str {
        if self.loading.is_some() {
            t!("bubble-file-cancel")
        } else {
            t!("gui-open")
        }
    }
}

/// How messages show what is in them besides their text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MediaLook {
    /// Where pictures are.
    pub pictures: MediaPlace,
    /// What files look like.
    pub files: Files,
    /// What has no bubble.
    pub bare: Bare,
    /// Where the buttons of bots are.
    pub bot_buttons: BotButtons,
}

impl MediaLook {
    /// A picture of this `kind` goes from one edge of a bubble to the other.
    fn is_wide(self, kind: MediaKind) -> bool {
        self.pictures == MediaPlace::Edges && is_picture(kind)
    }

    /// Media of this `kind` has no bubble, once there is a picture of it.
    fn is_bare(self, kind: MediaKind) -> bool {
        let is_round = kind == MediaKind::VideoNote && self.bare == Bare::Floating;
        kind == MediaKind::Sticker || is_round
    }

    /// Media of this `kind` is a circle with its name.
    fn is_row(self, kind: MediaKind) -> bool {
        !self.is_wide(kind) && file::is_row(kind, self.files)
    }
}

/// Media of this kind is something to look at: a photo, a video or an animation.
fn is_picture(kind: MediaKind) -> bool {
    use MediaKind::{Animation, Photo, Video};
    matches!(kind, Photo | Video | Animation)
}

/// A link preview card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkCardVm {
    /// The address a click opens.
    pub url: String,
    /// The site's name; may be empty.
    pub site_name: String,
    /// The page's title; may be empty.
    pub title: String,
    /// The description, shortened; may be empty.
    pub description: String,
    /// The downloaded thumbnail.
    pub thumbnail: Option<PathBuf>,
    /// The thumbnail is large, under the text, rather than a square beside it.
    pub large: bool,
}

/// A reaction pill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReactionVm {
    /// The emoji (sent back to toggle it).
    pub emoji: String,
    /// `👍 3`.
    pub label: String,
    /// How many people chose it.
    pub count: i32,
    /// Whether this is a custom-emoji placeholder (GUIs draw [`tgrs_assets::Icon::Star`]).
    pub custom: bool,
    /// The user chose it.
    pub chosen: bool,
}

/// A fenced code block ready to render with syntax-highlighted spans and a Copy button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeBlockVm {
    /// Zero-based index within the message (passed back in [`crate::session::Action::CopyCodeBlock`]).
    pub index: usize,
    /// Declared language identifier (may be empty).
    pub language: String,
    /// Header label shown above the code block (`"rust"` or localized `"Code"`).
    pub header: String,
    /// Localized copy button label.
    pub copy_label: &'static str,
    /// Raw source code body.
    pub code: String,
    /// Lexical syntax highlight spans covering `code`.
    pub tokens: Vec<SyntaxSpan>,
}

/// An expandable (or standard) blockquote block with its collapsed/expanded preview text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockquoteVm {
    /// Zero-based index within the message (passed back in [`crate::session::Action::ToggleBlockquote`]).
    pub index: usize,
    /// Displayed quote text (truncated to 3 lines when collapsed).
    pub text: String,
    /// Whether this quote can be expanded/collapsed.
    pub expandable: bool,
    /// Whether this quote is currently expanded.
    pub expanded: bool,
    /// Toggle button label when `expandable` is true.
    pub toggle_label: Option<&'static str>,
}

/// One tile inside a grouped media album collage.
#[derive(Debug, Clone, PartialEq)]
pub struct AlbumTileVm {
    /// Message identifier that this tile opens when clicked.
    pub message_id: i64,
    /// Media payload for this tile.
    pub media: MediaVm,
}

/// One message as drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct MessageVm {
    /// The message.
    pub id: i64,
    /// The user sent it.
    pub outgoing: bool,
    /// Who sent it.
    pub sender: String,
    /// The sender's initials, for the avatar.
    pub initials: String,
    /// Downloaded small profile photo for the sender's avatar, if available.
    pub sender_avatar: Option<PathBuf>,
    /// Seeds the sender's name and avatar colour.
    pub sender_seed: i64,
    /// Show the sender's name (an incoming message starting a group).
    pub show_sender: bool,
    /// Show the avatar beside it (incoming, group chat); `false` keeps the space.
    pub show_avatar: bool,
    /// Keep the avatar's space (incoming in a group chat).
    pub avatar_column: bool,
    /// It continues a group (less space above it).
    pub grouped: bool,
    /// No message of its group comes after it.
    pub last_in_group: bool,
    /// It is selected.
    pub selected: bool,
    /// It or others are.
    pub selecting: bool,
    /// It was jumped to.
    pub highlighted: bool,
    /// `Forwarded from …`.
    pub forwarded: Option<String>,
    /// The reply header.
    pub reply: Option<ReplyVm>,
    /// The picture or file (empty when rendered as a multi-tile `album`, or as `files`).
    pub media: Option<MediaVm>,
    /// The pictures of an album (non-empty only when 2+ album items are folded together).
    pub album: Vec<AlbumTileVm>,
    /// The messages of an album of files that are rows, each with its own `media` and text;
    /// this one has neither then.
    pub files: Vec<MessageVm>,
    /// Draw no bubble: a sticker or a round video message whose picture is there, or `emoji`.
    pub bare: bool,
    /// The one to three emoji that the message is, to be drawn large in place of its text.
    pub emoji: Vec<String>,
    /// The text, empty for none.
    pub text: TextVm,
    /// Syntax-highlighted fenced code blocks with per-block Copy actions.
    pub code_blocks: Vec<CodeBlockVm>,
    /// Collapsible blockquotes extracted from the message.
    pub blockquotes: Vec<BlockquoteVm>,
    /// The bytes of the text selected with the mouse.
    pub text_selection: Option<Range<usize>>,
    /// The mouse button is down on the text.
    pub text_dragging: bool,
    /// It has spoilers.
    pub has_spoiler: bool,
    /// Its spoilers are shown.
    pub spoiler_revealed: bool,
    /// The link preview.
    pub link_card: Option<LinkCardVm>,
    /// The first link, shortened, when there is no preview: `(url, label)`.
    pub bare_link: Option<(String, String)>,
    /// The reactions.
    pub reactions: Vec<ReactionVm>,
    /// The rows of buttons a bot put under the message.
    #[cfg(feature = "bot-keyboards")]
    pub inline_keyboard: Vec<Vec<tgrs_core::model::InlineButton>>,
    /// These are under its bubble, and not in it.
    pub buttons_below: bool,
    /// A button to forward it is beside it: [`MessageOp::Forward`].
    ///
    /// [`MessageOp::Forward`]: crate::session::MessageOp::Forward
    pub shares: bool,
    /// What is at its corners while the pointer is over it.
    pub corners: Corners,
    /// Its time, where that is on its picture or beside it, is seen only while the pointer is over
    /// the message.
    pub time_waits: bool,
    /// `edited 12:30 ✓✓`.
    pub meta: String,
    /// `edited 12:30`, with the time of day however old it is.
    pub time: String,
    /// Its read state (outgoing only).
    pub read: ReadMark,
    /// The quote a double click replies with.
    pub reply_quote: String,
}

impl MessageVm {
    /// Its row has a color behind it, where the theme's `[chat] selection` is `look`.
    pub fn has_colored_row(&self, look: Selection) -> bool {
        self.highlighted || (self.selected && look == Selection::Rows)
    }

    /// It and what is in it have the colors of a selected message.
    pub fn has_selected_colors(&self, look: Selection) -> bool {
        self.selected && look == Selection::Bubbles
    }

    /// What the mark at its right tells, if it has one: whether it is selected.
    pub fn check(&self, look: Selection) -> Option<bool> {
        (self.selecting && look == Selection::Bubbles).then_some(self.selected)
    }

    /// It has a picture, or more of them, and nothing else beside its text.
    pub fn has_pictures(&self) -> bool {
        let tiles = self.album.iter().map(|tile| &tile.media);
        let mut kinds = tiles.chain(&self.media).map(|media| media.kind).peekable();
        kinds.peek().is_some() && kinds.all(is_picture)
    }

    /// Something is under the media.
    pub fn has_more_under_media(&self) -> bool {
        self.has_words()
            || self.link_card.is_some()
            || !self.reactions.is_empty()
            || self.has_buttons_inside()
    }

    /// A bot put buttons under it, and they are in its bubble.
    pub fn has_buttons_inside(&self) -> bool {
        #[cfg(feature = "bot-keyboards")]
        let buttons = !self.inline_keyboard.is_empty();
        #[cfg(not(feature = "bot-keyboards"))]
        let buttons = false;
        buttons && !self.buttons_below
    }

    /// It has a text, or something quoted in that.
    pub fn has_words(&self) -> bool {
        !self.text.text.is_empty() || !self.code_blocks.is_empty() || !self.blockquotes.is_empty()
    }

    /// Something is over the media.
    pub fn has_more_over_media(&self) -> bool {
        self.show_sender || self.forwarded.is_some() || self.reply.is_some()
    }
}

/// What is in the corner of a button that does `action`, where a theme has it so.
#[cfg(feature = "bot-keyboards")]
pub const fn button_mark(action: &InlineButtonAction) -> Option<Icon> {
    match action {
        InlineButtonAction::Url(_) => Some(Icon::ButtonLink),
        InlineButtonAction::CopyText(_) => Some(Icon::ButtonCopy),
        InlineButtonAction::SwitchInline { .. } => Some(Icon::ButtonQuery),
        InlineButtonAction::Callback(_) => None,
    }
}

/// The box a picture of `w`×`h` is drawn in: scaled down to be at most `widest`, and not
/// much higher than wide, but never below 64 px. A sticker's is always small.
pub fn media_box(w: i32, h: i32, is_sticker: bool, widest: f32) -> (f32, f32) {
    let (max_w, max_h) = if is_sticker {
        (180.0_f32, 180.0_f32)
    } else {
        (widest, widest * 280.0 / 340.0)
    };
    if w <= 0 || h <= 0 {
        return if is_sticker {
            (160.0, 160.0)
        } else {
            (260.0_f32.min(widest), 190.0)
        };
    }
    let (wf, hf) = (w as f32, h as f32);
    let scale = (max_w / wf).min(max_h / hf).min(1.0);
    ((wf * scale).max(64.0), (hf * scale).max(64.0))
}

/// What the colours of `sender` are made from.
fn seed_of(sender: TdMessageSender) -> i64 {
    match sender {
        TdMessageSender::User(id) | TdMessageSender::Chat(id) => color_seed(id),
    }
}

/// Returns true when `span` is extracted into its own rich card (`CodeBlockVm`
/// or expandable `BlockquoteVm`) so it is not duplicated in the plain body text.
fn is_extracted_block(span: &tgrs_core::model::TextSpan) -> bool {
    (span.code_language.is_some() && !span.text.trim_matches('\n').is_empty())
        || (span.style.dim && span.quote_expandable && !span.text.trim().is_empty())
}

/// Visits the non-extracted lines and spans of `msg` in the exact layout order
/// produced by [`text_vm`], passing `None` for line breaks and `Some(span)` for spans.
/// The first line of media tells its kind, which neither a picture from edge to edge nor a circle
/// with its name needs.
fn visit_body_spans(
    msg: &MessageEntry,
    look: MediaLook,
    mut visit: impl FnMut(Option<&tgrs_core::model::TextSpan>),
) {
    let tells = |media: &Media| look.is_wide(media.kind) || look.is_row(media.kind);
    let kind = usize::from(msg.media().is_some_and(tells));
    let mut emitted_line = false;
    for line in msg.content().iter().skip(kind) {
        let had_extracted = line.iter().any(is_extracted_block);
        let kept_any_non_ws = line
            .iter()
            .any(|s| !is_extracted_block(s) && !s.text.trim().is_empty());
        // Skip lines that only contained extracted code blocks / expandable quotes
        // (and whitespace separators between them).
        if had_extracted && !kept_any_non_ws {
            continue;
        }
        if emitted_line {
            visit(None);
        }
        emitted_line = true;
        for span in line {
            if is_extracted_block(span) {
                continue;
            }
            visit(Some(span));
        }
    }
}

/// A message's body lines joined with `\n`, with styled stretches, omitting
/// fenced code blocks and expandable blockquotes that render as dedicated cards.
pub fn text_vm(msg: &MessageEntry, look: MediaLook) -> TextVm {
    let mut text = String::new();
    let mut runs = Vec::new();
    visit_body_spans(msg, look, |item| match item {
        None => text.push('\n'),
        Some(span) => {
            let start = text.len();
            text.push_str(&span.text);
            if text.len() > start && span.style != TextStyle::default() {
                runs.push(TextRun {
                    range: start..text.len(),
                    style: span.style,
                });
            }
        }
    });
    TextVm { text, runs }
}

/// Returns the interactive entity at `byte_offset` within [`text_vm`]'s body text.
pub fn body_entity_at_byte(
    msg: &MessageEntry,
    look: MediaLook,
    byte_offset: usize,
) -> Option<tgrs_core::model::EntityTarget> {
    let mut cursor = 0usize;
    let mut found = None;
    visit_body_spans(msg, look, |item| match item {
        None => cursor += 1,
        Some(span) => {
            let end = cursor + span.text.len();
            if found.is_none() && byte_offset >= cursor && byte_offset < end {
                found = span.interactive_target();
            }
            cursor = end;
        }
    });
    found
}

/// The emoji of `msg`, if it is a few of them and nothing else.
fn emoji_alone(msg: &MessageEntry) -> Option<Vec<String>> {
    let [line] = msg.content() else {
        return None;
    };
    let [span] = line.as_slice() else {
        return None;
    };
    let is_plain = span.style == TextStyle::default() && span.target.is_none();
    let is_text = matches!(msg.content_type(), MessageContentType::Text);
    if is_text && is_plain {
        emoji::alone(&span.text)
    } else {
        None
    }
}

impl Session {
    /// The download of `media`, while there is one and the theme shows it in the message.
    fn loading(&self, media: &Media) -> Option<Transfer> {
        let is_shown = self.config.loading == Loading::Ring;
        let transfer = is_shown.then(|| self.store.transfer(media.file.id));
        let transfer = transfer.flatten();
        // It may be listed as one while it is only looked for on disk
        transfer.filter(|transfer| {
            transfer.state == TransferState::Downloading && !self.store.has_file(&media.file)
        })
    }

    /// How much is there of the files that are loaded in the open chat, from 0 to 1, by their
    /// messages, where the theme shows that in them.
    pub fn loaded(&self) -> HashMap<i64, f32> {
        if self.store.transfers().is_empty() {
            return HashMap::new();
        }
        let parts = self.timeline.messages.iter().filter_map(|message| {
            let transfer = self.loading(message.media()?)?;
            Some((message.id(), transfer.part()))
        });
        parts.collect()
    }

    /// The file of the message `id` while it is loaded, where a press on it stops that.
    pub(in crate::session) fn loading_of(&self, id: i64) -> Option<i32> {
        let message = self.timeline.message(id)?;
        let transfer = self.loading(message.media()?)?;
        Some(transfer.file_id)
    }

    fn build_media_vm(&self, msg: &MessageEntry) -> Option<MediaVm> {
        let written = self.config.amounts;
        msg.media().map(|m| {
            let is_sticker = m.kind == MediaKind::Sticker;
            let is_animation = m.kind == MediaKind::Animation;
            let preview = m.inline_preview();
            let image = preview.and_then(|p| self.media.path(p.id).cloned());
            let moving = self.moving(m.moves().then_some(&m.file));
            let minithumbnail = m.minithumbnail.clone();
            let has_visual = image.is_some() || minithumbnail.is_some() || moving.is_some();
            let shows_picture =
                has_visual && (is_sticker || is_animation || m.kind == MediaKind::Photo);
            let look = self.config.media_look();
            let is_bare = has_visual && look.is_bare(m.kind);
            let is_row = look.is_row(m.kind) && !is_bare;
            let is_round = is_bare && m.kind == MediaKind::VideoNote;
            let is_here = self.store.has_file(&m.file);
            let loading = self.loading(m);
            let loaded = loading.as_ref();
            let loaded = loaded.map(|t| amounts::loaded(t.downloaded, t.size, written));
            let size = || {
                loaded
                    .clone()
                    .unwrap_or_else(|| amounts::size(m.file.size, written))
            };
            MediaVm {
                kind: m.kind,
                image,
                moving,
                minithumbnail,
                size: media_box(m.width, m.height, is_sticker, self.config.media_max_width),
                pixels: (m.width, m.height),
                length: (m.kind == MediaKind::Video || is_round).then(|| {
                    let length = amounts::length(m.duration_secs, written);
                    if let Some(loaded) = &loaded {
                        loaded.clone()
                    } else if is_round || is_here || m.file.size <= 0 {
                        length
                    } else {
                        format!("{length}, {}", amounts::size(m.file.size, written))
                    }
                }),
                is_unheard: self.is_unheard(self.open_chat_id(), msg),
                is_sticker,
                is_bare,
                file: is_row.then(|| {
                    let file = FileVm::new(m, [is_here, has_visual], written);
                    match &loaded {
                        Some(loaded) => file.while_loading(loaded.clone()),
                        None => file,
                    }
                }),
                file_label: (!shows_picture && !is_row && !is_bare).then(|| {
                    format!(
                        "{} · {} ({})",
                        m.kind.label(),
                        m.suggested_file_name(),
                        size()
                    )
                }),
                loading: loading.map(|t| t.part()),
                opens_externally: !is_sticker && !is_animation,
            }
        })
    }

    /// One message as drawn. `grouped` and `last_in_group` come from its timeline row;
    /// `is_group` is whether the chat is a group.
    pub fn message_vm(
        &self,
        msg: &MessageEntry,
        grouped: bool,
        last_in_group: bool,
        is_group: bool,
    ) -> MessageVm {
        self.message_vm_with_album(msg, &[], grouped, last_in_group, is_group)
    }

    /// One message (or grouped media album when `album_msgs.len() > 1`) as drawn.
    pub fn message_vm_with_album(
        &self,
        msg: &MessageEntry,
        album_msgs: &[&MessageEntry],
        grouped: bool,
        last_in_group: bool,
        is_group: bool,
    ) -> MessageVm {
        let id = msg.id();
        let store = &self.store;
        let sender_ref = msg.sender();
        let sender_seed = seed_of(sender_ref);
        let outgoing = matches!(sender_ref, TdMessageSender::User(uid) if uid == store.me());
        let sender = store
            .sender_name(sender_ref)
            .or_else(|| (!outgoing).then(|| store.name_of_open_chat_id()).flatten())
            .unwrap_or_else(|| {
                if outgoing {
                    t!("bubble-you")
                } else {
                    t!("bubble-unknown")
                }
                .to_owned()
            });
        let sender_avatar = (!outgoing)
            .then(|| {
                store
                    .sender_photo(sender_ref)
                    .and_then(|p| self.media.path(p.id).cloned())
            })
            .flatten();
        let read = if !outgoing {
            ReadMark::None
        } else if store.last_read_outbox_message_id() >= id {
            ReadMark::Read
        } else {
            ReadMark::Sent
        };
        let time = self.format_short_timestamp(msg.timestamp());
        let clock = self
            .local_time(msg.timestamp())
            .strftime("%H:%M")
            .to_string();
        let meta = if msg.is_edited() {
            t!("bubble-edited", time = time, suffix = read.suffix())
        } else {
            format!("{time}{}", read.suffix())
        };
        let clock = if msg.is_edited() {
            t!("bubble-edited", time = clock, suffix = "")
        } else {
            clock
        };
        let look = self.config.media_look();
        let all_rows =
            |msg: &&MessageEntry| msg.media().is_some_and(|media| look.is_row(media.kind));
        let has_files = album_msgs.len() > 1 && album_msgs.iter().all(all_rows);
        let files: Vec<_> = if has_files {
            let each = album_msgs.iter();
            each.map(|msg| self.message_vm(msg, true, false, is_group))
                .collect()
        } else {
            Vec::new()
        };
        let album = if album_msgs.len() > 1 && !has_files {
            let tiles = album_msgs.iter().filter_map(|item| {
                Some(AlbumTileVm {
                    message_id: item.id(),
                    media: self.build_media_vm(item)?,
                })
            });
            tiles.collect()
        } else {
            Vec::new()
        };
        let media = if album.is_empty() && !has_files {
            self.build_media_vm(msg)
        } else {
            None
        };
        let floating = self.config.bare == Bare::Floating;
        let emoji = floating.then(|| emoji_alone(msg)).flatten();
        let emoji = emoji.unwrap_or_default();
        let bare = !emoji.is_empty() || media.as_ref().is_some_and(|media| media.is_bare);
        // Each file has its own
        let no_words = bare || has_files;
        let reply = msg.reply_to().map(|r| match r {
            TdMessageReplyTo::Message(rm) => {
                let explicit_quote = rm
                    .quote
                    .as_deref()
                    .map(str::trim)
                    .filter(|q| !q.is_empty())
                    .map(|q| format!("“{}”", ellipsize(q, REPLY_SNIPPET)));
                let is_quote = explicit_quote.is_some();
                match self.timeline.message(rm.message_id) {
                    Some(target) => ReplyVm {
                        target: Some(rm.message_id),
                        sender: store
                            .sender_name(target.sender())
                            .unwrap_or_else(|| t!("bubble-message").to_owned()),
                        sender_seed: Some(seed_of(target.sender())),
                        text: explicit_quote
                            .unwrap_or_else(|| target.pinned_strip_preview(REPLY_SNIPPET)),
                        is_quote,
                    },
                    None => ReplyVm {
                        target: Some(rm.message_id),
                        sender: t!("bubble-reply").to_owned(),
                        sender_seed: None,
                        text: explicit_quote
                            .unwrap_or_else(|| t!("bubble-message-number", id = rm.message_id)),
                        is_quote,
                    },
                }
            }
            TdMessageReplyTo::Story(_) => ReplyVm {
                target: None,
                sender: t!("bubble-story").to_owned(),
                sender_seed: None,
                text: t!("bubble-replied-to-story").to_owned(),
                is_quote: false,
            },
        });
        let link_card = msg.link_preview().map(|lp| LinkCardVm {
            url: lp.url.clone(),
            site_name: lp.site_name.clone(),
            title: lp.title.clone(),
            description: ellipsize(&lp.description, LINK_DESCRIPTION),
            thumbnail: lp
                .thumbnail
                .as_ref()
                .and_then(|t| self.media.path(t.id).cloned()),
            large: lp.show_large_media,
        });
        let bare_link = if link_card.is_none() {
            msg.links().into_iter().next().map(|url| {
                let label = if url.chars().count() > BARE_LINK {
                    format!("{}…", url.chars().take(BARE_LINK).collect::<String>())
                } else {
                    url.clone()
                };
                (url, label)
            })
        } else {
            None
        };
        let named_always = self.config.sender_names == SenderNames::Always;
        let has_spoiler = msg.has_spoiler();
        let text_selection = self
            .timeline
            .text_selection
            .as_ref()
            .filter(|s| s.message_id == id);
        let shown = MessageVm {
            id,
            outgoing,
            initials: initials(&sender, self.config.initials),
            sender_avatar,
            show_sender: !outgoing && !grouped && !bare && (is_group || named_always),
            show_avatar: !outgoing && is_group && last_in_group,
            avatar_column: !outgoing && is_group,
            sender,
            sender_seed,
            grouped,
            last_in_group,
            selected: self.timeline.selected.contains(&id),
            selecting: !self.timeline.selected.is_empty(),
            highlighted: self.timeline.highlighted == Some(id),
            forwarded: (!bare || floating)
                .then(|| msg.forward_origin())
                .flatten()
                .map(|o| {
                    t!(
                        "bubble-forwarded-from",
                        name = store.forward_origin_label(o)
                    )
                }),
            reply,
            media,
            album,
            files,
            bare,
            emoji,
            text: if no_words {
                TextVm::default()
            } else {
                text_vm(msg, look)
            },
            code_blocks: if no_words {
                Vec::new()
            } else {
                msg.code_blocks()
                    .into_iter()
                    .enumerate()
                    .map(|(index, block)| {
                        let header = if block.language.is_empty() {
                            t!("bubble-code-label").to_owned()
                        } else {
                            block.language.clone()
                        };
                        let tokens = highlight_code(&block.language, &block.code);
                        CodeBlockVm {
                            index,
                            language: block.language,
                            header,
                            copy_label: t!("bubble-copy-code"),
                            code: block.code,
                            tokens,
                        }
                    })
                    .collect()
            },
            blockquotes: if no_words {
                Vec::new()
            } else {
                msg.blockquotes()
                    .into_iter()
                    .enumerate()
                    .filter(|(_, q)| q.expandable)
                    .map(|(index, q)| {
                        let expanded = self.timeline.expanded_quotes.contains(&(id, index));
                        let text = if expanded {
                            q.text
                        } else {
                            ellipsize(&q.text, 120)
                        };
                        BlockquoteVm {
                            index,
                            text,
                            expandable: true,
                            expanded,
                            toggle_label: Some(if expanded {
                                t!("bubble-collapse-quote")
                            } else {
                                t!("bubble-expand-quote")
                            }),
                        }
                    })
                    .collect()
            },
            text_selection: text_selection.map(TextSelection::range),
            text_dragging: text_selection.is_some_and(|s| s.dragging),
            has_spoiler,
            spoiler_revealed: !has_spoiler || self.timeline.revealed_spoilers.contains(&id),
            link_card,
            bare_link,
            reactions: msg
                .reactions()
                .iter()
                .map(|r| ReactionVm {
                    custom: r.emoji == tgrs_core::model::Reaction::CUSTOM,
                    count: r.count,
                    emoji: r.emoji.clone(),
                    label: format!("{} {}", r.emoji, r.count),
                    chosen: r.chosen,
                })
                .collect(),
            #[cfg(feature = "bot-keyboards")]
            inline_keyboard: match msg.reply_markup() {
                Some(ReplyMarkup::InlineKeyboard(rows)) => rows.clone(),
                _ => Vec::new(),
            },
            buttons_below: cfg!(feature = "bot-keyboards")
                && look.bot_buttons == BotButtons::Wide
                && matches!(
                    msg.reply_markup(),
                    Some(ReplyMarkup::InlineKeyboard(rows)) if !rows.is_empty()
                ),
            shares: false,
            corners: Corners::default(),
            time_waits: false,
            meta,
            time: clock,
            read,
            reply_quote: msg.pinned_strip_preview(64),
        };
        MessageVm {
            shares: self.shares(msg, &shown),
            corners: self.corners(&shown),
            time_waits: self.time_waits(msg, &shown),
            ..shown
        }
    }
}

#[cfg(test)]
mod tests;
