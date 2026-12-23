//! Conversions for TDLib inline query results.

use tdlib_rs::enums::InlineQueryResult;
use tgrs_core::model::{InlineBotResult, InlineResultKind};
use tgrs_i18n::t;

use super::message::media_file_from_td;

/// Converts a TDLib [`InlineQueryResult`] into a [`tgrs_core::model::InlineBotResult`].
pub fn inline_bot_result_from_td(result: &InlineQueryResult) -> InlineBotResult {
    match result {
        InlineQueryResult::Article(a) => InlineBotResult {
            id: a.id.clone(),
            kind: InlineResultKind::Article,
            title: non_empty(&a.title, t!("inline-query-article")),
            description: if !a.description.is_empty() {
                a.description.clone()
            } else {
                a.url.clone()
            },
            preview: a.thumbnail.as_ref().map(|t| media_file_from_td(&t.file)),
            animation: None,
        },
        InlineQueryResult::Animation(a) => InlineBotResult {
            id: a.id.clone(),
            kind: InlineResultKind::Gif,
            title: non_empty(
                &a.title,
                non_empty_str(&a.animation.file_name, t!("inline-query-gif")),
            ),
            description: format!("{}×{}", a.animation.width, a.animation.height),
            preview: a
                .animation
                .thumbnail
                .as_ref()
                .map(|t| media_file_from_td(&t.file)),
            animation: Some(media_file_from_td(&a.animation.animation)),
        },
        InlineQueryResult::Photo(p) => InlineBotResult {
            id: p.id.clone(),
            kind: InlineResultKind::Photo,
            title: non_empty(&p.title, t!("inline-query-photo")),
            description: p.description.clone(),
            preview: p.photo.sizes.first().map(|s| media_file_from_td(&s.photo)),
            animation: None,
        },
        InlineQueryResult::Video(v) => InlineBotResult {
            id: v.id.clone(),
            kind: InlineResultKind::Video,
            title: non_empty(
                &v.title,
                non_empty_str(&v.video.file_name, t!("inline-query-video")),
            ),
            description: v.description.clone(),
            preview: v
                .video
                .thumbnail
                .as_ref()
                .map(|t| media_file_from_td(&t.file)),
            animation: None,
        },
        InlineQueryResult::Document(d) => InlineBotResult {
            id: d.id.clone(),
            kind: InlineResultKind::Document,
            title: non_empty(
                &d.title,
                non_empty_str(&d.document.file_name, t!("inline-query-file")),
            ),
            description: d.description.clone(),
            preview: d
                .document
                .thumbnail
                .as_ref()
                .map(|t| media_file_from_td(&t.file)),
            animation: None,
        },
        InlineQueryResult::Sticker(s) => InlineBotResult {
            id: s.id.clone(),
            kind: InlineResultKind::Sticker,
            title: non_empty(&s.sticker.emoji, t!("inline-query-sticker")),
            description: t!("inline-query-sticker").to_owned(),
            preview: s
                .sticker
                .thumbnail
                .as_ref()
                .map(|t| media_file_from_td(&t.file))
                .or_else(|| Some(media_file_from_td(&s.sticker.sticker))),
            animation: None,
        },
        InlineQueryResult::Audio(a) => InlineBotResult {
            id: a.id.clone(),
            kind: InlineResultKind::Audio,
            title: non_empty(
                &a.audio.title,
                non_empty_str(&a.audio.file_name, t!("inline-query-audio")),
            ),
            description: a.audio.performer.clone(),
            preview: None,
            animation: None,
        },
        InlineQueryResult::VoiceNote(v) => InlineBotResult {
            id: v.id.clone(),
            kind: InlineResultKind::Voice,
            title: non_empty(&v.title, t!("inline-query-voice")),
            description: format!("{}s", v.voice_note.duration),
            preview: None,
            animation: None,
        },
        InlineQueryResult::Contact(c) => InlineBotResult {
            id: c.id.clone(),
            kind: InlineResultKind::Contact,
            title: format!("{} {}", c.contact.first_name, c.contact.last_name)
                .trim()
                .to_owned(),
            description: c.contact.phone_number.clone(),
            preview: c.thumbnail.as_ref().map(|t| media_file_from_td(&t.file)),
            animation: None,
        },
        InlineQueryResult::Location(l) => InlineBotResult {
            id: l.id.clone(),
            kind: InlineResultKind::Location,
            title: non_empty(&l.title, t!("inline-query-location")),
            description: format!("{:.4}, {:.4}", l.location.latitude, l.location.longitude),
            preview: l.thumbnail.as_ref().map(|t| media_file_from_td(&t.file)),
            animation: None,
        },
        InlineQueryResult::Venue(v) => InlineBotResult {
            id: v.id.clone(),
            kind: InlineResultKind::Venue,
            title: non_empty(&v.venue.title, t!("inline-query-venue")),
            description: v.venue.address.clone(),
            preview: v.thumbnail.as_ref().map(|t| media_file_from_td(&t.file)),
            animation: None,
        },
        InlineQueryResult::Game(g) => InlineBotResult {
            id: g.id.clone(),
            kind: InlineResultKind::Game,
            title: non_empty(&g.game.title, t!("inline-query-game")),
            description: g.game.description.clone(),
            preview: g
                .game
                .photo
                .sizes
                .first()
                .map(|s| media_file_from_td(&s.photo)),
            animation: None,
        },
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
