//! Inline bot query parsing (`@gif cat`, `@pic sunset`) and result models.

use tdlib_rs::enums::InlineQueryResult;

use crate::model::MediaFile;

/// Category of an inline bot result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InlineResultKind {
    /// Web article or text result.
    Article,
    /// Animated GIF / MP4 animation (e.g. `@gif`).
    Gif,
    /// Photo (e.g. `@pic`, `@bing`).
    Photo,
    /// Video (e.g. `@vid`).
    Video,
    /// Sticker.
    Sticker,
    /// Generic document / file.
    Document,
    /// Audio track.
    Audio,
    /// Voice note.
    Voice,
    /// Contact card.
    Contact,
    /// Map location.
    Location,
    /// Venue.
    Venue,
    /// Telegram game.
    Game,
}

impl InlineResultKind {
    /// Short human-readable badge label for UI display.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Article => "Article",
            Self::Gif => "GIF",
            Self::Photo => "Photo",
            Self::Video => "Video",
            Self::Sticker => "Sticker",
            Self::Document => "File",
            Self::Audio => "Audio",
            Self::Voice => "Voice",
            Self::Contact => "Contact",
            Self::Location => "Location",
            Self::Venue => "Venue",
            Self::Game => "Game",
        }
    }
}

/// One selectable result returned by an inline bot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineBotResult {
    /// Unique result id passed to `sendInlineQueryResultMessage`.
    pub id: String,
    /// Result category.
    pub kind: InlineResultKind,
    /// Primary title or fallback label.
    pub title: String,
    /// Optional subtitle / description.
    pub description: String,
    /// Optional thumbnail/preview file that can be downloaded and rendered.
    pub preview: Option<MediaFile>,
    /// Optional animated media file (e.g. MP4/GIF for `InlineResultKind::Gif`).
    pub animation: Option<MediaFile>,
}

/// Complete response from `getInlineQueryResults`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InlineQueryResponse {
    /// Query id required by `sendInlineQueryResultMessage`.
    pub query_id: i64,
    /// Bot username (without `@`).
    pub bot_username: String,
    /// Query text after `@username `.
    pub query: String,
    /// Returned inline results.
    pub results: Vec<InlineBotResult>,
    /// Pagination offset for loading more results (empty if none).
    pub next_offset: String,
}

/// Parses an inline bot trigger from composer input (e.g. `"@gif happy cat"` -> `Some(("gif", "happy cat"))`).
///
/// Mirrors official Telegram Desktop: triggers only when the input starts with `@`
/// followed by a valid Telegram username (`3..=32` ASCII letters/digits/underscores,
/// starting with a letter) and a space.
pub fn parse_inline_bot_query(input: &str) -> Option<(&str, &str)> {
    let rest = input.strip_prefix('@')?;
    let space_idx = rest.find(' ')?;
    let username = &rest[..space_idx];
    if username.len() < 3 || username.len() > 32 {
        return None;
    }
    let mut chars = username.chars();
    let first = chars.next()?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    if !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return None;
    }
    Some((username, &rest[space_idx + 1..]))
}

impl From<&InlineQueryResult> for InlineBotResult {
    fn from(result: &InlineQueryResult) -> Self {
        match result {
            InlineQueryResult::Article(a) => Self {
                id: a.id.clone(),
                kind: InlineResultKind::Article,
                title: non_empty(&a.title, "Article"),
                description: if !a.description.is_empty() {
                    a.description.clone()
                } else {
                    a.url.clone()
                },
                preview: a.thumbnail.as_ref().map(|t| MediaFile::from(&t.file)),
                animation: None,
            },
            InlineQueryResult::Animation(a) => Self {
                id: a.id.clone(),
                kind: InlineResultKind::Gif,
                title: non_empty(&a.title, non_empty_str(&a.animation.file_name, "GIF")),
                description: format!("{}×{}", a.animation.width, a.animation.height),
                preview: a
                    .animation
                    .thumbnail
                    .as_ref()
                    .map(|t| MediaFile::from(&t.file)),
                animation: Some(MediaFile::from(&a.animation.animation)),
            },
            InlineQueryResult::Photo(p) => Self {
                id: p.id.clone(),
                kind: InlineResultKind::Photo,
                title: non_empty(&p.title, "Photo"),
                description: p.description.clone(),
                preview: p.photo.sizes.first().map(|s| MediaFile::from(&s.photo)),
                animation: None,
            },
            InlineQueryResult::Video(v) => Self {
                id: v.id.clone(),
                kind: InlineResultKind::Video,
                title: non_empty(&v.title, non_empty_str(&v.video.file_name, "Video")),
                description: v.description.clone(),
                preview: v.video.thumbnail.as_ref().map(|t| MediaFile::from(&t.file)),
                animation: None,
            },
            InlineQueryResult::Document(d) => Self {
                id: d.id.clone(),
                kind: InlineResultKind::Document,
                title: non_empty(&d.title, non_empty_str(&d.document.file_name, "Document")),
                description: d.description.clone(),
                preview: d
                    .document
                    .thumbnail
                    .as_ref()
                    .map(|t| MediaFile::from(&t.file)),
                animation: None,
            },
            InlineQueryResult::Sticker(s) => Self {
                id: s.id.clone(),
                kind: InlineResultKind::Sticker,
                title: non_empty(&s.sticker.emoji, "Sticker"),
                description: "Sticker".to_owned(),
                preview: s
                    .sticker
                    .thumbnail
                    .as_ref()
                    .map(|t| MediaFile::from(&t.file))
                    .or_else(|| Some(MediaFile::from(&s.sticker.sticker))),
                animation: None,
            },
            InlineQueryResult::Audio(a) => Self {
                id: a.id.clone(),
                kind: InlineResultKind::Audio,
                title: non_empty(&a.audio.title, non_empty_str(&a.audio.file_name, "Audio")),
                description: a.audio.performer.clone(),
                preview: None,
                animation: None,
            },
            InlineQueryResult::VoiceNote(v) => Self {
                id: v.id.clone(),
                kind: InlineResultKind::Voice,
                title: non_empty(&v.title, "Voice note"),
                description: format!("{}s", v.voice_note.duration),
                preview: None,
                animation: None,
            },
            InlineQueryResult::Contact(c) => Self {
                id: c.id.clone(),
                kind: InlineResultKind::Contact,
                title: format!("{} {}", c.contact.first_name, c.contact.last_name)
                    .trim()
                    .to_owned(),
                description: c.contact.phone_number.clone(),
                preview: c.thumbnail.as_ref().map(|t| MediaFile::from(&t.file)),
                animation: None,
            },
            InlineQueryResult::Location(l) => Self {
                id: l.id.clone(),
                kind: InlineResultKind::Location,
                title: non_empty(&l.title, "Location"),
                description: format!("{:.4}, {:.4}", l.location.latitude, l.location.longitude),
                preview: l.thumbnail.as_ref().map(|t| MediaFile::from(&t.file)),
                animation: None,
            },
            InlineQueryResult::Venue(v) => Self {
                id: v.id.clone(),
                kind: InlineResultKind::Venue,
                title: non_empty(&v.venue.title, "Venue"),
                description: v.venue.address.clone(),
                preview: v.thumbnail.as_ref().map(|t| MediaFile::from(&t.file)),
                animation: None,
            },
            InlineQueryResult::Game(g) => Self {
                id: g.id.clone(),
                kind: InlineResultKind::Game,
                title: non_empty(&g.game.title, "Game"),
                description: g.game.description.clone(),
                preview: g
                    .game
                    .photo
                    .sizes
                    .first()
                    .map(|s| MediaFile::from(&s.photo)),
                animation: None,
            },
        }
    }
}

fn non_empty(value: &str, fallback: &str) -> String {
    if value.trim().is_empty() {
        fallback.to_owned()
    } else {
        value.to_owned()
    }
}

fn non_empty_str<'a>(value: &'a str, fallback: &'a str) -> &'a str {
    if value.trim().is_empty() {
        fallback
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_inline_bot_queries_with_space() {
        assert_eq!(parse_inline_bot_query("@gif cat"), Some(("gif", "cat")));
        assert_eq!(parse_inline_bot_query("@gif "), Some(("gif", "")));
        assert_eq!(
            parse_inline_bot_query("@pic_bot sunset over tokyo"),
            Some(("pic_bot", "sunset over tokyo"))
        );
    }

    #[test]
    fn ignores_non_inline_inputs() {
        assert_eq!(parse_inline_bot_query("hello @gif cat"), None);
        assert_eq!(parse_inline_bot_query("@gif"), None);
        assert_eq!(parse_inline_bot_query("@ab query"), None);
        assert_eq!(parse_inline_bot_query("@123bot query"), None);
        assert_eq!(parse_inline_bot_query("@bad-name query"), None);
    }
}
