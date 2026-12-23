//! Inline bot query parsing (`@gif cat`, `@pic sunset`) and result models.

use crate::model::MediaFile;
use tgrs_i18n::t;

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
    pub fn label(self) -> &'static str {
        match self {
            Self::Article => t!("inline-query-article"),
            Self::Gif => t!("inline-query-gif"),
            Self::Photo => t!("inline-query-photo"),
            Self::Video => t!("inline-query-video"),
            Self::Sticker => t!("inline-query-sticker"),
            Self::Document => t!("inline-query-file"),
            Self::Audio => t!("inline-query-audio"),
            Self::Voice => t!("inline-query-voice"),
            Self::Contact => t!("inline-query-contact"),
            Self::Location => t!("inline-query-location"),
            Self::Venue => t!("inline-query-venue"),
            Self::Game => t!("inline-query-game"),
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

#[cfg(test)]
mod tests;
