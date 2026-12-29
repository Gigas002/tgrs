//! One message of the timeline as drawn: the sender, the reply and forward headers, the
//! media, the formatted text, the link card, reactions and the time line.

use std::{ops::Range, path::PathBuf};
use tgrs_i18n::t;

use tgrs_core::{
    model::{
        MediaKind, MessageEntry, TdMessageReplyTo, TdMessageSender, TextStyle,
        format_short_timestamp, format_size, local_time,
    },
    syntax::{SyntaxSpan, highlight_code},
};

use super::{ReadMark, ellipsize, initials};
use crate::session::{Session, text_selection::TextSelection};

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
    /// What it says, shortened.
    pub text: String,
}

/// The picture or file of a message.
#[derive(Debug, Clone, PartialEq)]
pub struct MediaVm {
    /// What it is.
    pub kind: MediaKind,
    /// The downloaded preview (or the animation itself) to draw.
    pub image: Option<PathBuf>,
    /// The base64 JPEG minithumbnail to draw while the preview isn't there.
    pub minithumbnail: Option<String>,
    /// The box to draw the picture in, in logical pixels.
    pub size: (f32, f32),
    /// A sticker: drawn without a bubble.
    pub is_sticker: bool,
    /// `Photo · name.jpg (1.2 MB)`, when the media shows as a file row instead of a picture.
    pub file_label: Option<String>,
    /// A click opens it with the default application (anything but stickers and GIFs).
    pub opens_externally: bool,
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
    /// Zero-based index within the message (passed back in [`Action::CopyCodeBlock`]).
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
    /// Zero-based index within the message (passed back in [`Action::ToggleBlockquote`]).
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
    /// It was jumped to.
    pub highlighted: bool,
    /// `Forwarded from …`.
    pub forwarded: Option<String>,
    /// The reply header.
    pub reply: Option<ReplyVm>,
    /// The picture or file.
    pub media: Option<MediaVm>,
    /// Draw no bubble: a sticker whose picture is there.
    pub bare: bool,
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
    /// `edited 12:30 ✓✓`.
    pub meta: String,
    /// `edited 12:30`, with the time of day however old it is.
    pub time: String,
    /// Its read state (outgoing only).
    pub read: ReadMark,
    /// The quote a double click replies with.
    pub reply_quote: String,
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
        TdMessageSender::User(id) | TdMessageSender::Chat(id) => id,
    }
}

/// A message's lines joined with `\n`, with the styled stretches; offsets match
/// [`MessageEntry::message_content_to_string`].
pub fn text_vm(msg: &MessageEntry) -> TextVm {
    let mut text = String::new();
    let mut runs = Vec::new();
    for (i, line) in msg.content().iter().enumerate() {
        if i > 0 {
            text.push('\n');
        }
        for span in line {
            let start = text.len();
            text.push_str(&span.text);
            if text.len() > start && span.style != TextStyle::default() {
                runs.push(TextRun {
                    range: start..text.len(),
                    style: span.style,
                });
            }
        }
    }
    TextVm { text, runs }
}

impl Session {
    /// One message as drawn. `grouped` and `last_in_group` come from its timeline row;
    /// `is_group` is whether the chat is a group.
    pub fn message_vm(
        &self,
        msg: &MessageEntry,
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
        let read = if !outgoing {
            ReadMark::None
        } else if store.last_read_outbox_message_id() >= id {
            ReadMark::Read
        } else {
            ReadMark::Sent
        };
        let time = format_short_timestamp(msg.timestamp());
        let clock = local_time(msg.timestamp()).strftime("%H:%M").to_string();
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
        let media = msg.media().map(|m| {
            let is_sticker = m.kind == MediaKind::Sticker;
            let is_animation = m.kind == MediaKind::Animation;
            let image = is_animation
                .then(|| self.media.path(m.file.id).cloned())
                .flatten()
                .or_else(|| {
                    m.inline_preview()
                        .and_then(|p| self.media.path(p.id).cloned())
                });
            let minithumbnail = m.minithumbnail.clone();
            let has_visual = image.is_some() || minithumbnail.is_some();
            let shows_picture =
                has_visual && (is_sticker || is_animation || m.kind == MediaKind::Photo);
            MediaVm {
                kind: m.kind,
                image,
                minithumbnail,
                size: media_box(m.width, m.height, is_sticker, self.config.media_max_width),
                is_sticker,
                file_label: (!shows_picture).then(|| {
                    format!(
                        "{} · {} ({})",
                        m.kind.label(),
                        m.suggested_file_name(),
                        format_size(m.file.size)
                    )
                }),
                opens_externally: !is_sticker && !is_animation,
            }
        });
        let bare = media
            .as_ref()
            .is_some_and(|m| m.is_sticker && (m.image.is_some() || m.minithumbnail.is_some()));
        let reply = msg.reply_to().map(|r| match r {
            TdMessageReplyTo::Message(rm) => match self.timeline.message(rm.message_id) {
                Some(target) => ReplyVm {
                    target: Some(rm.message_id),
                    sender: store
                        .sender_name(target.sender())
                        .unwrap_or_else(|| t!("bubble-message").to_owned()),
                    sender_seed: Some(seed_of(target.sender())),
                    text: target.pinned_strip_preview(REPLY_SNIPPET),
                },
                None => ReplyVm {
                    target: Some(rm.message_id),
                    sender: t!("bubble-reply").to_owned(),
                    sender_seed: None,
                    text: t!("bubble-message-number", id = rm.message_id),
                },
            },
            TdMessageReplyTo::Story(_) => ReplyVm {
                target: None,
                sender: t!("bubble-story").to_owned(),
                sender_seed: None,
                text: t!("bubble-replied-to-story").to_owned(),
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
        let has_spoiler = msg.has_spoiler();
        let text_selection = self
            .timeline
            .text_selection
            .as_ref()
            .filter(|s| s.message_id == id);
        MessageVm {
            id,
            outgoing,
            initials: initials(&sender),
            show_sender: !outgoing && !grouped && !bare,
            show_avatar: !outgoing && is_group && last_in_group,
            avatar_column: !outgoing && is_group,
            sender,
            sender_seed,
            grouped,
            last_in_group,
            selected: self.timeline.selected.contains(&id),
            highlighted: self.timeline.highlighted == Some(id),
            forwarded: (!bare).then(|| msg.forward_origin()).flatten().map(|o| {
                t!(
                    "bubble-forwarded-from",
                    name = store.forward_origin_label(o)
                )
            }),
            reply,
            media,
            bare,
            text: if bare {
                TextVm::default()
            } else {
                text_vm(msg)
            },
            code_blocks: if bare {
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
            blockquotes: if bare {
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
            meta,
            time: clock,
            read,
            reply_quote: msg.pinned_strip_preview(64),
        }
    }
}

#[cfg(test)]
mod tests;
