//! A message, as the chat lays it out and as the pinned messages popup shows it in full.
//!
//! [`props`] and [`full_props`] read the message, the store and the settings into plain
//! values; [`render`] and [`render_full`] draw those with the theme.
//!
//! ```text
//! ─────────────── 2026-12-06 ───────────────
//!   Ferris 12:30 (edited) ✓✓
//!   ↪ Ada first line of the replied message
//!   [photo] 1.2 MiB
//!   the caption, wrapped
//!   👍 3  ❤ 1
//! ```

use jiff::civil::Date;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use tgrs_app::session::view_model::ReadMark;
use tgrs_assets::Icon;
use tgrs_core::model::{
    Media, MediaKind, MessageContentType, MessageEntry, TdMessageReplyTo, TdMessageSender,
    TextLine, TextStyle, format_duration, format_size, format_timestamp_on,
};
use tgrs_i18n::t;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::{
    app::context::AppContext,
    settings::{BorderSurface, HighlightGroup, Theme},
    ui::terminal::{sanitize_terminal_line, sanitize_terminal_text},
};

/// Columns before message content, where the selected message's card border goes.
pub const MESSAGE_PREFIX_WIDTH: u16 = 2;
/// Messages from the same sender closer than this share one header.
pub const AUTHOR_GROUP_MAX_GAP_SECS: i32 = 7 * 60;

/// How message text is drawn: the base style, and the theme's styles for
/// links, mentions and code when they're shown in full (not in previews).
#[derive(Clone, Copy, Default)]
struct ContentStyle {
    base: Style,
    link: Option<Style>,
    mention: Option<Style>,
    code: Option<Style>,
    spoiler_revealed: bool,
}

impl From<Style> for ContentStyle {
    fn from(base: Style) -> Self {
        Self {
            base,
            ..Self::default()
        }
    }
}

impl ContentStyle {
    fn message_body(theme: &Theme, spoiler_revealed: bool) -> Self {
        Self {
            base: theme.style(HighlightGroup::MessageBody),
            link: Some(theme.style(HighlightGroup::MessageLink)),
            mention: Some(theme.style(HighlightGroup::MentionOther)),
            code: Some(theme.style(HighlightGroup::InlineCode)),
            spoiler_revealed,
        }
    }

    /// Combines a text style from the message with these styles.
    fn merge(&self, text: TextStyle) -> Style {
        let mut style = self.base;
        let mut modifier = Modifier::empty();
        // Semantic styles from the theme, or a modifier where there's none
        for (enabled, themed, fallback) in [
            (text.link, self.link, Modifier::UNDERLINED),
            (text.mention, self.mention, Modifier::BOLD),
            (text.code, self.code, Modifier::DIM),
        ] {
            if enabled {
                match themed {
                    Some(themed) => style = style.patch(themed),
                    None => modifier.insert(fallback),
                }
            }
        }
        for (enabled, flag) in [
            (text.bold, Modifier::BOLD),
            (text.italic, Modifier::ITALIC),
            (text.underline, Modifier::UNDERLINED),
            (text.strikethrough, Modifier::CROSSED_OUT),
            (
                text.dim || (text.spoiler && !self.spoiler_revealed),
                Modifier::DIM,
            ),
        ] {
            if enabled {
                modifier.insert(flag);
            }
        }
        style.add_modifier(modifier)
    }

    fn masks(&self, text: TextStyle) -> bool {
        text.spoiler && !self.spoiler_revealed
    }
}

/// Replaces non-whitespace characters with width-matched block glyphs (`░`) to obscure a spoiler.
fn mask_spoiler(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c == '\n' || c.is_whitespace() {
            out.push(c);
        } else {
            let cols = c.width().unwrap_or(1).max(1);
            for _ in 0..cols {
                out.push('░');
            }
        }
    }
    out
}

/// A message in full, as plain values: the pinned messages popup's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FullProps {
    /// Who sent it.
    pub sender: String,
    /// Whether you sent it.
    pub mine: bool,
    /// The edited mark, or nothing.
    pub edited: String,
    /// Sent or seen, for your messages; nothing for others'.
    pub status: String,
    /// When it was sent, read against today.
    pub time: String,
    /// What it replies to.
    pub reply: Option<FullReply>,
    /// Its text.
    pub text: Vec<TextLine>,
}

/// What a message in full replies to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FullReply {
    /// Before the name.
    pub prefix: String,
    /// Who sent the original, or `Story`.
    pub name: String,
    /// The original's text; none for a story.
    pub lines: Option<Vec<TextLine>>,
}

/// `entry` in full. `is_unread`, for your messages, says whether it was seen.
pub fn full_props(
    entry: &MessageEntry,
    myself: bool,
    app_context: &AppContext,
    is_unread: bool,
) -> FullProps {
    let store = app_context.store();
    let use_emoji = app_context.app_config().use_emoji_icons;
    let (reply_prefix, edited_str, sent_str, seen_str) = if use_emoji {
        (t!("tui-message-reply-to"), "✏️", "📤", "👀")
    } else {
        (
            t!("tui-message-reply-to-plain"),
            t!("tui-message-edited-plain"),
            "[✓]",
            "[o o]",
        )
    };
    let reply = entry.reply_to().and_then(|reply_to| match reply_to {
        TdMessageReplyTo::Message(message) => {
            (store.open_chat_id().as_i64() == message.chat_id).then(|| {
                let original = store.get_message(message.message_id);
                FullReply {
                    prefix: reply_prefix.to_owned(),
                    name: store
                        .try_name_from_chats_or_users(
                            original.as_ref().map(|m| m.sender_id()).unwrap_or(-1),
                        )
                        .unwrap_or_default(),
                    // A blank line when the original isn't loaded
                    lines: Some(match original {
                        Some(original) => original.content().to_vec(),
                        None => vec![TextLine::new()],
                    }),
                }
            })
        }
        TdMessageReplyTo::Story(_) => Some(FullReply {
            prefix: reply_prefix.to_owned(),
            name: t!("tui-message-story").to_owned(),
            lines: None,
        }),
    });
    let status = match (myself, is_unread) {
        (true, true) => sent_str,
        (true, false) => seen_str,
        (false, _) => "",
    };
    FullProps {
        sender: match entry.sender() {
            TdMessageSender::User(user_id) => store.try_name_from_chats_or_users(user_id),
            TdMessageSender::Chat(chat_id) => store.name_from_chats(chat_id),
        }
        .unwrap_or_default(),
        mine: myself,
        edited: if entry.is_edited() { edited_str } else { "" }.to_owned(),
        status: status.to_owned(),
        time: format_timestamp_on(
            &crate::ui::clock::local_time(entry.timestamp()),
            app_context.today(),
        ),
        reply,
        text: entry.content().to_vec(),
    }
}

/// The lines of a message in full: its header, what it replies to, and its text wrapped to
/// `wrap_width` (-1 only splits on newlines).
pub fn render_full(props: &FullProps, theme: &Theme, wrap_width: i32) -> Text<'static> {
    let name_style = theme.style(if props.mine {
        HighlightGroup::SelfMessageAuthor
    } else {
        HighlightGroup::MessageAuthor
    });
    let secondary = theme.style(HighlightGroup::MessageSecondary);
    let mut text = Text::default();
    text.extend(vec![Line::from(vec![
        Span::styled(sanitize_terminal_line(&props.sender), name_style),
        Span::raw(" "),
        Span::raw(props.edited.clone()),
        Span::raw(" "),
        Span::raw(props.status.clone()),
        Span::raw(" "),
        Span::styled(props.time.clone(), theme.style(HighlightGroup::Timestamp)),
    ])]);
    if let Some(reply) = &props.reply {
        text.extend(vec![Line::from(vec![
            Span::styled(reply.prefix.clone(), secondary),
            Span::styled(sanitize_terminal_line(&reply.name), secondary),
        ])]);
        if let Some(lines) = &reply.lines {
            text.extend(wrap_text_lines(lines, &secondary.into(), wrap_width));
        }
    }
    text.extend(wrap_text_lines(
        &props.text,
        &theme.style(HighlightGroup::MessageBody).into(),
        wrap_width,
    ));
    text
}

/// Formatted lines as styled lines. `wrap_width` -1 only splits on newlines; otherwise
/// lines wrap by display width (so emoji/CJK don't overflow).
fn wrap_text_lines(
    content: &[TextLine],
    content_style: &ContentStyle,
    wrap_width: i32,
) -> Vec<Line<'static>> {
    if wrap_width == -1 {
        // No wrap - split on newlines within spans
        let mut lines = Vec::new();
        for line in content {
            let mut current_line = Line::default();

            for span in line.iter() {
                let clean = sanitize_terminal_text(&span.text);
                let text = if content_style.masks(span.style) {
                    mask_spoiler(&clean)
                } else {
                    clean
                };
                if text.contains('\n') {
                    // Split this span on newlines
                    let parts: Vec<&str> = text.split('\n').collect();
                    for (i, part) in parts.iter().enumerate() {
                        if i > 0 {
                            // Push current line and start a new one
                            lines.push(std::mem::take(&mut current_line));
                        }
                        if !part.is_empty() {
                            current_line.spans.push(Span::styled(
                                (*part).to_string(),
                                content_style.merge(span.style),
                            ));
                        }
                    }
                } else {
                    current_line
                        .spans
                        .push(Span::styled(text, content_style.merge(span.style)));
                }
            }

            if !current_line.spans.is_empty() || lines.is_empty() {
                lines.push(current_line);
            }
        }
        lines
    } else {
        // Wrap by display width (so emoji/CJK don't overflow)
        // Preserve blank lines and newlines within content
        let wrap = wrap_width.max(1) as usize;
        let mut lines = Vec::new();
        let mut current_line = Line::default();
        let mut current_line_width = 0usize;

        for line in content {
            // Preserve blank lines
            if line.is_empty() || line.iter().all(|s| s.text.trim().is_empty()) {
                if !current_line.spans.is_empty() {
                    lines.push(std::mem::take(&mut current_line));
                    current_line_width = 0;
                }
                lines.push(Line::from(""));
                continue;
            }

            // Wrap non-blank lines, handling newlines within spans
            for span in line.iter() {
                let hidden = content_style.masks(span.style);
                let style = content_style.merge(span.style);
                let clean = sanitize_terminal_text(&span.text);
                if !hidden && let Some(lang) = &span.code_language {
                    let clean_lang = sanitize_terminal_line(lang);
                    if !current_line.spans.is_empty() {
                        lines.push(std::mem::take(&mut current_line));
                        current_line_width = 0;
                    }
                    if !clean_lang.is_empty() {
                        lines.push(Line::from(Span::styled(
                            format!("── {clean_lang} ──"),
                            Style::default().fg(Color::Cyan).add_modifier(Modifier::DIM),
                        )));
                    }
                    for code_line in clean.trim_matches('\n').split('\n') {
                        let mut rendered_line = Line::default();
                        for tok in tgrs_core::syntax::highlight_code(&clean_lang, code_line) {
                            let fg = match tok.kind {
                                tgrs_core::syntax::SyntaxTokenKind::Keyword => Color::Magenta,
                                tgrs_core::syntax::SyntaxTokenKind::String => Color::Green,
                                tgrs_core::syntax::SyntaxTokenKind::Comment => Color::DarkGray,
                                tgrs_core::syntax::SyntaxTokenKind::Number => Color::Yellow,
                                tgrs_core::syntax::SyntaxTokenKind::Type => Color::Cyan,
                                tgrs_core::syntax::SyntaxTokenKind::Macro => Color::Blue,
                                tgrs_core::syntax::SyntaxTokenKind::DiffAdd => Color::Green,
                                tgrs_core::syntax::SyntaxTokenKind::DiffDel => Color::Red,
                                tgrs_core::syntax::SyntaxTokenKind::Punctuation
                                | tgrs_core::syntax::SyntaxTokenKind::Plain => Color::Reset,
                            };
                            let tok_style = if fg == Color::Reset {
                                style
                            } else {
                                style.fg(fg)
                            };
                            rendered_line
                                .spans
                                .push(Span::styled(code_line[tok.range].to_owned(), tok_style));
                        }
                        lines.push(rendered_line);
                    }
                    continue;
                }
                for c in clean.chars() {
                    // Handle newline characters by starting a new line
                    if c == '\n' {
                        lines.push(std::mem::take(&mut current_line));
                        current_line_width = 0;
                        continue;
                    }

                    let w = c.width().unwrap_or(1);
                    if (c == ' ' && current_line_width >= wrap)
                        || (current_line_width + w > wrap && current_line_width > 0)
                    {
                        lines.push(std::mem::take(&mut current_line));
                        current_line_width = 0;
                    }
                    let rendered = if hidden && !c.is_whitespace() {
                        "░".repeat(w.max(1))
                    } else {
                        c.to_string()
                    };
                    current_line.spans.push(Span::styled(rendered, style));
                    current_line_width += w;
                }
            }
        }
        if !current_line.spans.is_empty() {
            lines.push(current_line);
        }
        lines
    }
}

/// How a message sits among its neighbors in the chat.
#[derive(Debug, Clone, Copy, Default)]
pub struct MessageRow {
    /// First message of its sender's group: shows the name and time.
    pub show_header: bool,
    /// Last message of its group: followed by a blank line.
    pub bottom_gap: bool,
    /// First message of a day: preceded by a date line.
    pub new_day: bool,
    /// First unread incoming message: preceded by the unread divider.
    pub first_unread: bool,
    /// The selected message.
    pub selected: bool,
    /// The message the composer is replying to.
    pub reply_target: bool,
    /// Rows left blank for the image preview, drawn over them later.
    pub preview_rows: u16,
    /// Whether spoiler spans in this message are revealed.
    pub spoiler_revealed: bool,
}

/// The lines of one message, and where its preview rows start.
pub struct MessageLines {
    /// The lines.
    pub lines: Vec<Line<'static>>,
    /// Index in `lines` of the first preview row.
    pub preview_row: Option<u16>,
}

/// Whether `entry` starts a new sender group after `previous` with gap limit `max_gap_secs`.
pub fn starts_author_group(
    previous: Option<&MessageEntry>,
    entry: &MessageEntry,
    max_gap_secs: i32,
) -> bool {
    previous.is_none_or(|previous| {
        previous.sender_id() != entry.sender_id()
            || entry.timestamp() - previous.timestamp() >= max_gap_secs
            || local_date(previous.timestamp()) != local_date(entry.timestamp())
    })
}

/// Whether `entry` is on a different day than `previous`.
pub fn starts_new_day(previous: Option<&MessageEntry>, entry: &MessageEntry) -> bool {
    previous
        .is_none_or(|previous| local_date(previous.timestamp()) != local_date(entry.timestamp()))
}

fn local_date(timestamp: i32) -> Date {
    crate::ui::clock::local_time(timestamp).date()
}

/// A message as the chat lays it out, as plain values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Props {
    /// The date line before it, on a new day.
    pub date: Option<String>,
    /// Whether the unread divider comes before it.
    pub unread_divider: bool,
    /// The author line, first in a sender's group.
    pub header: Option<Header>,
    /// `Forwarded from <origin>` line, when the message was forwarded.
    pub forwarded_from: Option<String>,
    /// What it replies to.
    pub reply: Option<Reply>,
    /// The media's label.
    pub attachment: Option<String>,
    /// Its text (a media message's caption).
    pub text: Vec<TextLine>,
    /// Whether spoiler spans in `text` are currently revealed.
    pub spoiler_revealed: bool,
    /// Compact link-preview lines under the message text.
    pub link_preview: Option<LinkPreviewLines>,
    /// Rows left blank for the image preview, drawn over them later.
    pub preview_rows: u16,
    /// Whether it's pinned.
    pub pinned: bool,
    /// Its reactions.
    pub reactions: Vec<Chip>,
    /// Whether the composer replies to it.
    pub reply_target: bool,
    /// When selected, framed by a card with this time.
    pub card: Option<String>,
    /// Whether a blank line follows it, last in its group.
    pub bottom_gap: bool,
}

/// A message's author line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// Who sent it.
    pub author: String,
    /// Whether you did.
    pub mine: bool,
    /// The time it was sent.
    pub time: String,
    /// Whether it was edited.
    pub edited: bool,
    /// For your messages, whether it was read.
    pub read: Option<bool>,
}

/// The line about what a message replies to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    /// Who sent the original; empty when unknown.
    pub name: String,
    /// Its first line.
    pub preview: String,
}

/// Compact link-preview metadata drawn under a message with a web preview.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkPreviewLines {
    /// Site name and/or page title (or URL fallback).
    pub header: String,
    /// Short single-line description snippet, if any.
    pub description: String,
}

/// A reaction, like `👍 3`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chip {
    /// The emoji and the count.
    pub label: String,
    /// Whether it's yours.
    pub chosen: bool,
}

/// `entry` as the chat lays it out in `width` columns (the list's inner width), placed
/// among its neighbors by `row`.
pub fn props(entry: &MessageEntry, row: MessageRow, app_context: &AppContext, width: u16) -> Props {
    let store = app_context.store();
    let width = usize::from(width).max(8);
    // Room for the card's borders on both sides
    let content_width = width.saturating_sub(2 * usize::from(MESSAGE_PREFIX_WIDTH));
    let myself = entry.sender_id() == store.me();
    let time = crate::ui::clock::local_time(entry.timestamp())
        .strftime("%H:%M")
        .to_string();
    let (attachment, text) = match entry.content_type() {
        // The first line is the media summary, replaced by the label
        MessageContentType::Media(media) => {
            let mut label = attachment_label(media);
            if entry.media_album_id().is_some() {
                label.push_str(&format!(" · {}", t!("tui-message-album")));
            }
            (
                Some(label),
                entry.content().get(1..).unwrap_or_default().to_vec(),
            )
        }
        _ => (None, entry.content().to_vec()),
    };
    let forwarded_from = entry.forward_origin().map(|origin| {
        t!(
            "bubble-forwarded-from",
            name = store.forward_origin_label(origin)
        )
    });
    let link_preview = entry.link_preview().and_then(|preview| {
        let header = match (preview.site_name.trim(), preview.title.trim()) {
            ("", "") => preview.url.trim().to_owned(),
            (site, "") => site.to_owned(),
            ("", title) => title.to_owned(),
            (site, title) => format!("{site} · {title}"),
        };
        let description = tgrs_core::model::one_line(preview.description.trim(), content_width);
        (!header.is_empty() || !description.is_empty()).then_some(LinkPreviewLines {
            header,
            description,
        })
    });
    Props {
        date: row.new_day.then(|| {
            crate::ui::clock::local_time(entry.timestamp())
                .strftime(" %Y-%m-%d ")
                .to_string()
        }),
        unread_divider: row.first_unread,
        header: row.show_header.then(|| Header {
            author: sender_name(entry, app_context),
            mine: myself,
            time: time.clone(),
            edited: entry.is_edited(),
            read: myself.then(|| entry.id() <= store.last_read_outbox_message_id()),
        }),
        forwarded_from,
        reply: reply(entry, app_context, content_width),
        attachment,
        text,
        spoiler_revealed: row.spoiler_revealed,
        link_preview,
        preview_rows: row.preview_rows,
        pinned: entry.is_pinned(),
        reactions: entry
            .reactions()
            .iter()
            .map(|reaction| Chip {
                label: format!("{} {}", reaction.emoji, reaction.count),
                chosen: reaction.chosen,
            })
            .collect(),
        reply_target: row.reply_target,
        card: row.selected.then_some(time),
        bottom_gap: row.bottom_gap,
    }
}

fn sender_name(entry: &MessageEntry, app_context: &AppContext) -> String {
    let store = app_context.store();
    match entry.sender() {
        TdMessageSender::User(user_id) => store.try_name_from_chats_or_users(user_id),
        TdMessageSender::Chat(chat_id) => store.name_from_chats(chat_id),
    }
    .filter(|name| !name.is_empty())
    .unwrap_or_else(|| t!("tui-message-unknown").to_owned())
}

/// What `entry` replies to, its preview at most `width` characters; none for a message in
/// another chat.
fn reply(entry: &MessageEntry, app_context: &AppContext, width: usize) -> Option<Reply> {
    let store = app_context.store();
    let (name, preview) = match entry.reply_to()? {
        TdMessageReplyTo::Message(reply) => {
            if store.open_chat_id().as_i64() != reply.chat_id {
                return None;
            }
            let explicit_quote = reply
                .quote
                .as_deref()
                .map(str::trim)
                .filter(|q| !q.is_empty())
                .map(|q| format!("“{}”", tgrs_core::model::one_line(q, width)));
            match store.get_message(reply.message_id) {
                Some(original) => (
                    sender_name(&original, app_context),
                    explicit_quote.unwrap_or_else(|| original.pinned_strip_preview(width)),
                ),
                None => (
                    String::new(),
                    explicit_quote.unwrap_or_else(|| t!("tui-message-original-message").to_owned()),
                ),
            }
        }
        TdMessageReplyTo::Story(_) => (String::new(), t!("tui-message-story").to_owned()),
    };
    Some(Reply { name, preview })
}

/// A message laid out like concord's: an author line, the content indented under it, then
/// the preview rows. The selected message is framed by a card. `width` is the list's inner
/// width.
pub fn render(props: &Props, theme: &Theme, width: u16) -> MessageLines {
    let width = usize::from(width).max(8);
    // Room for the card's borders on both sides
    let content_width = width.saturating_sub(2 * usize::from(MESSAGE_PREFIX_WIDTH));

    let mut separators = Vec::new();
    if let Some(date) = &props.date {
        separators.push(separator_line(
            date,
            width,
            theme.style(HighlightGroup::DateDivider),
        ));
    }
    if props.unread_divider {
        separators.push(unread_divider_line(width, theme));
    }

    let mut body: Vec<Vec<Span<'static>>> = Vec::new();
    if let Some(header) = &props.header {
        body.push(header_spans(header, theme, content_width));
    }
    if let Some(forwarded) = &props.forwarded_from {
        body.push(vec![Span::styled(
            truncate_display_width(&sanitize_terminal_line(forwarded), content_width),
            theme.style(HighlightGroup::MessageSecondary),
        )]);
    }
    if let Some(reply) = &props.reply {
        body.push(reply_spans(reply, theme, content_width));
    }
    if let Some(attachment) = &props.attachment {
        body.push(vec![Span::styled(
            sanitize_terminal_line(attachment),
            theme.style(HighlightGroup::MessageAttachment),
        )]);
    }
    body.extend(
        wrap_text_lines(
            &props.text,
            &ContentStyle::message_body(theme, props.spoiler_revealed),
            content_width as i32,
        )
        .into_iter()
        .map(|line| line.spans),
    );
    if let Some(preview) = &props.link_preview {
        let bar = Span::styled("▎ ", theme.style(HighlightGroup::MessageLink));
        let inner_w = content_width.saturating_sub(2).max(1);
        if !preview.header.is_empty() {
            body.push(vec![
                bar.clone(),
                Span::styled(
                    truncate_display_width(&sanitize_terminal_line(&preview.header), inner_w),
                    theme.style(HighlightGroup::MessageLink),
                ),
            ]);
        }
        if !preview.description.is_empty() {
            body.push(vec![
                bar,
                Span::styled(
                    truncate_display_width(&sanitize_terminal_line(&preview.description), inner_w),
                    theme.style(HighlightGroup::MessageSecondary),
                ),
            ]);
        }
    }
    let preview_row = (props.preview_rows > 0).then_some(body.len());
    body.extend(std::iter::repeat_with(Vec::new).take(usize::from(props.preview_rows)));
    body.extend(reaction_lines(props, theme, content_width));

    let prefix = if props.reply_target {
        Span::styled("▎ ", theme.style(HighlightGroup::ReplyTargetBorder))
    } else {
        Span::raw(" ".repeat(usize::from(MESSAGE_PREFIX_WIDTH)))
    };
    let mut lines: Vec<Line<'static>> = body
        .into_iter()
        .map(|spans| {
            let mut line = vec![prefix.clone()];
            line.extend(spans);
            Line::from(line)
        })
        .collect();
    if props.bottom_gap {
        lines.push(Line::default());
    }

    let mut preview_row = preview_row;
    if let Some(time) = &props.card {
        let has_header = props.header.is_some();
        lines = card_lines(lines, time, width, props.bottom_gap, has_header, theme);
        if !has_header {
            preview_row = preview_row.map(|row| row + 1);
        }
    }
    let offset = separators.len();
    separators.extend(lines);
    MessageLines {
        lines: separators,
        preview_row: preview_row.map(|row| (row + offset) as u16),
    }
}

/// The pin badge and reaction chips like `👍 3`, wrapped to `width`; ours
/// are highlighted.
fn reaction_lines(props: &Props, theme: &Theme, width: usize) -> Vec<Vec<Span<'static>>> {
    let mut chips: Vec<Span<'static>> = Vec::new();
    if props.pinned {
        chips.push(Span::styled(
            Icon::Pin.glyph(),
            theme.style(HighlightGroup::PinnedBadge),
        ));
    }
    for chip in &props.reactions {
        let group = if chip.chosen {
            HighlightGroup::SelfReaction
        } else {
            HighlightGroup::Reaction
        };
        chips.push(Span::styled(
            sanitize_terminal_line(&chip.label),
            theme.style(group),
        ));
    }
    let mut lines: Vec<Vec<Span<'static>>> = Vec::new();
    let mut used = 0;
    for chip in chips {
        let chip_width = chip.width();
        match lines.last_mut() {
            Some(line) if used + 2 + chip_width <= width => {
                line.push(Span::raw("  "));
                line.push(chip);
                used += 2 + chip_width;
            }
            _ => {
                lines.push(vec![chip]);
                used = chip_width;
            }
        }
    }
    lines
}

/// The author, cut to leave room for the time, the edited mark and the read receipt.
fn header_spans(header: &Header, theme: &Theme, width: usize) -> Vec<Span<'static>> {
    let mut trailer = vec![
        Span::raw(" "),
        Span::styled(
            header.time.clone(),
            theme.style(HighlightGroup::MessageTimestamp),
        ),
    ];
    if header.edited {
        trailer.push(Span::styled(
            " (edited)",
            theme.style(HighlightGroup::Edited),
        ));
    }
    if let Some(read) = header.read {
        let (mark, group) = if read {
            (ReadMark::Read, HighlightGroup::ReadReceipt)
        } else {
            (ReadMark::Sent, HighlightGroup::Muted)
        };
        trailer.push(Span::styled(mark.suffix(), theme.style(group)));
    }
    let trailer_width: usize = trailer.iter().map(Span::width).sum();
    let author_group = if header.mine {
        HighlightGroup::SelfMessageAuthor
    } else {
        HighlightGroup::MessageAuthor
    };
    let clean_author = sanitize_terminal_line(&header.author);
    let author = truncate_display_width(&clean_author, width.saturating_sub(trailer_width).max(1));
    let mut spans = vec![Span::styled(author, theme.style(author_group))];
    spans.extend(trailer);
    spans
}

/// `↪ Name  first line of the replied message`, muted, on one line.
fn reply_spans(reply: &Reply, theme: &Theme, width: usize) -> Vec<Span<'static>> {
    let secondary = theme.style(HighlightGroup::MessageSecondary);
    let mut spans = vec![Span::styled(
        format!("{} ", Icon::Forward.glyph()),
        secondary,
    )];
    let mut used = 2;
    if !reply.name.is_empty() {
        let clean_name = sanitize_terminal_line(&reply.name);
        let name = truncate_display_width(&clean_name, width.saturating_sub(used).max(1));
        used += name.width() + 1;
        spans.push(Span::styled(
            name,
            theme.apply(HighlightGroup::Strong, secondary),
        ));
        spans.push(Span::raw(" "));
    }
    let clean_preview = sanitize_terminal_line(&reply.preview);
    spans.push(Span::styled(
        truncate_display_width(&clean_preview, width.saturating_sub(used).max(1)),
        secondary,
    ));
    spans
}

/// `[photo] 1.2 MiB`, `[file: report.pdf] 2.0 KiB`, `[video] 1:15 · 3.4 MiB`.
pub fn attachment_label(media: &Media) -> String {
    let kind = match media.kind {
        MediaKind::Photo => t!("tui-message-photo"),
        MediaKind::Video => t!("tui-message-video"),
        MediaKind::Animation => t!("tui-message-gif"),
        MediaKind::Audio => t!("tui-message-audio"),
        MediaKind::Voice => t!("tui-message-voice"),
        MediaKind::VideoNote => t!("tui-message-video-message"),
        MediaKind::Sticker => t!("tui-message-sticker"),
        MediaKind::Document => t!("tui-message-file"),
    };
    let mut label = match (media.title(), media.file_name.as_str()) {
        ("", "") => format!("[{kind}]"),
        ("", name) => format!("[{kind}: {name}]"),
        (title, _) => format!("[{kind}: {title}]"),
    };
    let mut details = Vec::new();
    if media.duration_secs > 0 {
        details.push(format_duration(media.duration_secs));
    }
    if media.file.size > 0 {
        details.push(format_size(media.file.size));
    }
    if !details.is_empty() {
        label.push(' ');
        label.push_str(&details.join(" · "));
    }
    label
}

/// Frames message lines in a card, replacing the selection prefix with the
/// left border and padding to `width` for the right one. A message without a
/// header gets an empty top border and its time on the bottom border.
fn card_lines(
    lines: Vec<Line<'static>>,
    sent_time: &str,
    width: usize,
    has_bottom_gap: bool,
    has_header: bool,
    theme: &Theme,
) -> Vec<Line<'static>> {
    let border = theme.border_set(BorderSurface::Message);
    let border_style = theme.style(HighlightGroup::MessageSelectedBorder);
    let time_style = theme.style(HighlightGroup::MessageTimestamp);
    let last_index = lines.len().saturating_sub(1);
    let border_time = (!has_header).then_some(sent_time);

    let content_line = |line: Line<'static>, top: bool| {
        let mut spans: Vec<Span<'static>> = line.spans.into_iter().skip(1).collect();
        let left = if top {
            format!("{}{}", border.top_left, border.horizontal_top)
        } else {
            format!("{} ", border.vertical_left)
        };
        spans.insert(0, Span::styled(left, border_style));
        let used: usize = spans.iter().map(Span::width).sum();
        let right = if top {
            border.top_right.to_owned()
        } else {
            format!(" {}", border.vertical_right)
        };
        let fill = if top { border.horizontal_top } else { " " };
        let padding = width.saturating_sub(used).saturating_sub(right.width());
        spans.push(Span::styled(fill.repeat(padding), border_style));
        spans.push(Span::styled(right, border_style));
        Line::from(spans)
    };
    let bottom_line = || {
        let inner = width.saturating_sub(2);
        match border_time.filter(|time| inner > time.width() + 3) {
            Some(time) => Line::from(vec![
                Span::styled(
                    format!(
                        "{}{}",
                        border.bottom_left,
                        border
                            .horizontal_bottom
                            .repeat(inner.saturating_sub(time.width() + 3))
                    ),
                    border_style,
                ),
                Span::styled(format!(" {time} "), time_style),
                Span::styled(
                    format!("{}{}", border.horizontal_bottom, border.bottom_right),
                    border_style,
                ),
            ]),
            None => Line::from(Span::styled(
                format!(
                    "{}{}{}",
                    border.bottom_left,
                    border.horizontal_bottom.repeat(inner),
                    border.bottom_right
                ),
                border_style,
            )),
        }
    };

    let mut card = Vec::new();
    if !has_header {
        card.push(Line::from(Span::styled(
            format!(
                "{}{}{}",
                border.top_left,
                border.horizontal_top.repeat(width.saturating_sub(2)),
                border.top_right
            ),
            border_style,
        )));
    }
    for (index, line) in lines.into_iter().enumerate() {
        card.push(if has_bottom_gap && index == last_index {
            bottom_line()
        } else {
            content_line(line, index == 0 && has_header)
        });
    }
    if !has_bottom_gap {
        card.push(bottom_line());
    }
    card
}

/// `──── label ────` across `width`.
fn separator_line(label: &str, width: usize, style: Style) -> Line<'static> {
    let label_width = label.width();
    let dashes = width.max(label_width + 2).saturating_sub(label_width);
    let left = dashes / 2;
    Line::from(Span::styled(
        format!("{}{label}{}", "─".repeat(left), "─".repeat(dashes - left)),
        style,
    ))
}

/// A red rule with a `New` tag on the right, before the first unread message.
fn unread_divider_line(width: usize, theme: &Theme) -> Line<'static> {
    const TAG: &str = " New ";
    let style = theme.style(HighlightGroup::UnreadDivider);
    if width <= TAG.width() + 2 {
        return Line::from(Span::styled("─".repeat(width), style));
    }
    Line::from(vec![
        Span::styled("─".repeat(width - TAG.width()), style),
        Span::styled(TAG, theme.apply(HighlightGroup::Strong, style)),
    ])
}

/// `text` cut to `width` columns, ending in `…` when cut.
pub fn truncate_display_width(text: &str, width: usize) -> String {
    if text.width() <= width {
        return text.to_owned();
    }
    let mut out = String::new();
    let mut used = 0;
    for c in text.chars() {
        let w = c.width().unwrap_or(0);
        if used + w + 1 > width {
            break;
        }
        out.push(c);
        used += w;
    }
    out.push('…');
    out
}

#[cfg(test)]
mod tests;
