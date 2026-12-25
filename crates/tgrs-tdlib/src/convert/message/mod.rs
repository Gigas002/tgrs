//! Conversions from TDLib messages, files, link previews, and reactions into [`tgrs_core`] models.

use tdlib_rs::enums::{
    LinkPreviewType, MessageContent, MessageOrigin, MessageReplyTo, MessageSender, ReactionType,
    StickerFormat, TextEntityType, ThumbnailFormat,
};
use tdlib_rs::types::{FormattedText, MessageInteractionInfo, Photo, Thumbnail};
use tgrs_core::model::{
    ForwardOrigin, LinkPreview, Media, MediaFile, MediaKind, MessageContentType, MessageEntry,
    Reaction, TdMessageReplyTo, TdMessageSender, TextLine, TextSpan, TextStyle, format_timestamp,
};
use tgrs_i18n::t;

use super::td_enums::{reply_to_message_from_td, reply_to_story_from_td};

/// Converts a TDLib [`tdlib_rs::types::File`] into [`MediaFile`].
pub fn media_file_from_td(file: &tdlib_rs::types::File) -> MediaFile {
    MediaFile {
        id: file.id,
        local_path: file.local.path.clone(),
        is_downloaded: file.local.is_downloading_completed,
        size: if file.size > 0 {
            file.size
        } else {
            file.expected_size
        },
    }
}

/// Text shown for a TDLib reaction (emoji, custom-emoji placeholder, or star).
pub fn reaction_emoji(reaction: &ReactionType) -> String {
    match reaction {
        ReactionType::Emoji(e) => e.emoji.clone(),
        ReactionType::CustomEmoji(_) => "✨".to_owned(),
        ReactionType::Paid => "⭐".to_owned(),
    }
}

/// Extracts reactions from TDLib [`MessageInteractionInfo`].
pub fn reactions_from_td(info: Option<&MessageInteractionInfo>) -> Vec<Reaction> {
    let Some(reactions) = info.and_then(|info| info.reactions.as_ref()) else {
        return Vec::new();
    };
    reactions
        .reactions
        .iter()
        .map(|reaction| Reaction {
            emoji: reaction_emoji(&reaction.r#type),
            count: reaction.total_count,
            chosen: reaction.is_chosen,
        })
        .collect()
}

/// Converts a TDLib [`tdlib_rs::types::Message`] into [`MessageEntry`].
pub fn message_entry_from_td(message: &tdlib_rs::types::Message) -> MessageEntry {
    let (content, content_type) = message_content_with_type(&message.content);
    let link_preview = extract_link_preview(&message.content);
    let forward_origin = message
        .forward_info
        .as_ref()
        .map(|info| match &info.origin {
            MessageOrigin::User(u) => ForwardOrigin::User(u.sender_user_id),
            MessageOrigin::HiddenUser(h) => ForwardOrigin::HiddenUser(h.sender_name.clone()),
            MessageOrigin::Chat(c) => ForwardOrigin::Chat {
                chat_id: c.sender_chat_id,
                signature: c.author_signature.clone(),
            },
            MessageOrigin::Channel(ch) => ForwardOrigin::Channel {
                chat_id: ch.chat_id,
                signature: ch.author_signature.clone(),
            },
        });
    MessageEntry::from_parts(
        message.id,
        match &message.sender_id {
            MessageSender::User(user) => TdMessageSender::User(user.user_id),
            MessageSender::Chat(chat) => TdMessageSender::Chat(chat.chat_id),
        },
        content,
        content_type,
        link_preview,
        message.reply_to.as_ref().map(|reply| match reply {
            MessageReplyTo::Message(message) => {
                TdMessageReplyTo::Message(reply_to_message_from_td(message))
            }
            MessageReplyTo::Story(story) => TdMessageReplyTo::Story(reply_to_story_from_td(story)),
        }),
        message.date,
        message.edit_date != 0,
        message.is_pinned,
        reactions_from_td(message.interaction_info.as_ref()),
        message.can_be_saved,
    )
    .with_forward_origin(forward_origin)
}

/// Replaces a [`MessageEntry`]'s content from a TDLib [`MessageContent`].
pub fn apply_message_content(entry: &mut MessageEntry, content: &MessageContent) {
    let (lines, content_type) = message_content_with_type(content);
    let link_preview = extract_link_preview(content);
    entry.set_parsed_content(lines, content_type, link_preview);
}

fn single_line(text: impl Into<String>) -> Vec<TextLine> {
    vec![vec![TextSpan::plain(text)]]
}

/// The media summary line followed by the caption.
fn media_content(caption: &FormattedText, media: Media) -> (Vec<TextLine>, MessageContentType) {
    let mut lines = single_line(media.summary());
    lines.extend(format_message_content(caption));
    (lines, MessageContentType::Media(media))
}

/// Thumbnails in formats that decode to a still image.
/// Photo sizes at least this large (in pixels, on the longer side) are sharp
/// enough for the chat preview.
const CHAT_PHOTO_SIZE: i32 = 320;

/// The smallest photo size that still looks sharp in the chat, unless that is
/// the full photo anyway.
fn chat_photo_size(sizes: &[tdlib_rs::types::PhotoSize]) -> Option<MediaFile> {
    let (_, smaller) = sizes.split_last()?;
    smaller
        .iter()
        .filter(|size| size.width.max(size.height) >= CHAT_PHOTO_SIZE)
        .min_by_key(|size| size.width.max(size.height))
        .map(|size| media_file_from_td(&size.photo))
}

pub(crate) fn still_thumbnail(thumbnail: Option<&Thumbnail>) -> Option<MediaFile> {
    thumbnail
        .filter(|thumbnail| {
            matches!(
                thumbnail.format,
                ThumbnailFormat::Jpeg
                    | ThumbnailFormat::Png
                    | ThumbnailFormat::Webp
                    | ThumbnailFormat::Gif
            )
        })
        .map(|thumbnail| media_file_from_td(&thumbnail.file))
}

fn preview_photo_file(photo: &Photo) -> Option<MediaFile> {
    chat_photo_size(&photo.sizes)
        .or_else(|| photo.sizes.last().map(|s| media_file_from_td(&s.photo)))
}

fn extract_link_preview(content: &MessageContent) -> Option<Box<LinkPreview>> {
    let MessageContent::MessageText(m) = content else {
        return None;
    };
    let lp = m.link_preview.as_ref()?;
    let thumbnail = match &lp.r#type {
        LinkPreviewType::Unsupported
        | LinkPreviewType::Story(_)
        | LinkPreviewType::LiveStory(_)
        | LinkPreviewType::StoryAlbum(_)
        | LinkPreviewType::GroupCall
        | LinkPreviewType::VideoChat(_)
        | LinkPreviewType::WebApp(_) => return None,
        LinkPreviewType::Article(a) => a.photo.as_ref().and_then(preview_photo_file),
        LinkPreviewType::Photo(p) => preview_photo_file(&p.photo),
        LinkPreviewType::App(a) => a.photo.as_ref().and_then(preview_photo_file),
        LinkPreviewType::Video(v) => v
            .cover
            .as_ref()
            .and_then(preview_photo_file)
            .or_else(|| still_thumbnail(v.video.thumbnail.as_ref())),
        LinkPreviewType::Animation(a) => still_thumbnail(a.animation.thumbnail.as_ref()),
        LinkPreviewType::EmbeddedVideoPlayer(v) => {
            v.thumbnail.as_ref().and_then(preview_photo_file)
        }
        LinkPreviewType::EmbeddedAnimationPlayer(a) => {
            a.thumbnail.as_ref().and_then(preview_photo_file)
        }
        LinkPreviewType::EmbeddedAudioPlayer(a) => {
            a.thumbnail.as_ref().and_then(preview_photo_file)
        }
        LinkPreviewType::Document(d) => still_thumbnail(d.document.thumbnail.as_ref()),
        LinkPreviewType::Chat(c) => c
            .photo
            .as_ref()
            .and_then(|p| p.sizes.first())
            .map(|s| media_file_from_td(&s.photo)),
        LinkPreviewType::User(u) => u
            .photo
            .as_ref()
            .and_then(|p| p.sizes.first())
            .map(|s| media_file_from_td(&s.photo)),
        LinkPreviewType::Sticker(s) => still_thumbnail(s.sticker.thumbnail.as_ref()),
        _ => None,
    };

    let site_name = lp.site_name.trim().to_owned();
    let title = lp.title.trim().to_owned();
    let description = lp.description.text.trim().to_owned();
    if site_name.is_empty() && title.is_empty() && description.is_empty() && thumbnail.is_none() {
        return None;
    }

    Some(Box::new(LinkPreview {
        url: lp.url.clone(),
        site_name,
        title,
        description,
        thumbnail,
        show_large_media: lp.show_large_media || lp.has_large_media,
    }))
}

fn message_content_with_type(content: &MessageContent) -> (Vec<TextLine>, MessageContentType) {
    match content {
        MessageContent::MessageText(m) => {
            (format_message_content(&m.text), MessageContentType::Text)
        }
        MessageContent::MessagePhoto(photo) => {
            // The last size is usually the largest
            let sizes = &photo.photo.sizes;
            let largest = sizes.last();
            let file = largest
                .map(|size| media_file_from_td(&size.photo))
                .unwrap_or_default();
            media_content(
                &photo.caption,
                Media {
                    kind: MediaKind::Photo,
                    preview: Some(file.clone()),
                    thumbnail: chat_photo_size(sizes),
                    file,
                    file_name: String::new(),
                    mime_type: "image/jpeg".into(),
                    duration_secs: 0,
                    width: largest.map_or(0, |s| s.width),
                    height: largest.map_or(0, |s| s.height),
                    minithumbnail: photo.photo.minithumbnail.as_ref().map(|m| m.data.clone()),
                },
            )
        }
        MessageContent::MessageVideo(video) => media_content(
            &video.caption,
            Media {
                kind: MediaKind::Video,
                file: media_file_from_td(&video.video.video),
                file_name: video.video.file_name.clone(),
                mime_type: video.video.mime_type.clone(),
                duration_secs: video.video.duration,
                width: video.video.width,
                height: video.video.height,
                minithumbnail: video.video.minithumbnail.as_ref().map(|m| m.data.clone()),
                preview: still_thumbnail(video.video.thumbnail.as_ref()),
                thumbnail: None,
            },
        ),
        MessageContent::MessageAnimation(animation) => media_content(
            &animation.caption,
            Media {
                kind: MediaKind::Animation,
                file: media_file_from_td(&animation.animation.animation),
                file_name: animation.animation.file_name.clone(),
                mime_type: animation.animation.mime_type.clone(),
                duration_secs: animation.animation.duration,
                width: animation.animation.width,
                height: animation.animation.height,
                minithumbnail: animation
                    .animation
                    .minithumbnail
                    .as_ref()
                    .map(|m| m.data.clone()),
                preview: still_thumbnail(animation.animation.thumbnail.as_ref()),
                thumbnail: None,
            },
        ),
        MessageContent::MessageAudio(audio) => {
            let audio_info = &audio.audio;
            let file_name = match (audio_info.performer.is_empty(), audio_info.title.is_empty()) {
                (false, false) => format!("{} – {}", audio_info.performer, audio_info.title),
                (true, false) => audio_info.title.clone(),
                _ => audio_info.file_name.clone(),
            };
            media_content(
                &audio.caption,
                Media {
                    kind: MediaKind::Audio,
                    file: media_file_from_td(&audio_info.audio),
                    file_name,
                    mime_type: audio_info.mime_type.clone(),
                    duration_secs: audio_info.duration,
                    width: 0,
                    height: 0,
                    minithumbnail: audio_info
                        .album_cover_minithumbnail
                        .as_ref()
                        .map(|m| m.data.clone()),
                    preview: still_thumbnail(audio_info.album_cover_thumbnail.as_ref()),
                    thumbnail: None,
                },
            )
        }
        MessageContent::MessageVoiceNote(voice) => media_content(
            &voice.caption,
            Media {
                kind: MediaKind::Voice,
                file: media_file_from_td(&voice.voice_note.voice),
                file_name: String::new(),
                mime_type: voice.voice_note.mime_type.clone(),
                duration_secs: voice.voice_note.duration,
                width: 0,
                height: 0,
                minithumbnail: None,
                preview: None,
                thumbnail: None,
            },
        ),
        MessageContent::MessageVideoNote(note) => media_content(
            &FormattedText::default(),
            Media {
                kind: MediaKind::VideoNote,
                file: media_file_from_td(&note.video_note.video),
                file_name: String::new(),
                mime_type: "video/mp4".into(),
                duration_secs: note.video_note.duration,
                width: note.video_note.length,
                height: note.video_note.length,
                minithumbnail: note
                    .video_note
                    .minithumbnail
                    .as_ref()
                    .map(|m| m.data.clone()),
                preview: still_thumbnail(note.video_note.thumbnail.as_ref()),
                thumbnail: None,
            },
        ),
        MessageContent::MessageSticker(sticker) => {
            let sticker = &sticker.sticker;
            let file = media_file_from_td(&sticker.sticker);
            let (mime_type, preview) = match sticker.format {
                StickerFormat::Webp => ("image/webp", Some(file.clone())),
                StickerFormat::Tgs => (
                    "application/x-tgsticker",
                    still_thumbnail(sticker.thumbnail.as_ref()),
                ),
                StickerFormat::Webm => ("video/webm", still_thumbnail(sticker.thumbnail.as_ref())),
            };
            let media = Media {
                kind: MediaKind::Sticker,
                file,
                file_name: String::new(),
                mime_type: mime_type.into(),
                duration_secs: 0,
                width: sticker.width,
                height: sticker.height,
                minithumbnail: None,
                preview,
                thumbnail: None,
            };
            let summary = format!("{} {}", media.summary(), sticker.emoji);
            (
                single_line(summary.trim_end()),
                MessageContentType::Media(media),
            )
        }
        MessageContent::MessageDocument(doc) => media_content(
            &doc.caption,
            Media {
                kind: MediaKind::Document,
                file: media_file_from_td(&doc.document.document),
                file_name: doc.document.file_name.clone(),
                mime_type: doc.document.mime_type.clone(),
                duration_secs: 0,
                width: 0,
                height: 0,
                minithumbnail: doc.document.minithumbnail.as_ref().map(|m| m.data.clone()),
                preview: still_thumbnail(doc.document.thumbnail.as_ref()),
                thumbnail: None,
            },
        ),
        MessageContent::MessageCall(call) => {
            let text = match (call.is_video, call.duration > 0) {
                (true, false) => t!("message-video-call").to_owned(),
                (false, false) => t!("message-call").to_owned(),
                (true, true) => t!("message-video-call-lasted", seconds = call.duration),
                (false, true) => t!("message-call-lasted", seconds = call.duration),
            };
            (single_line(text), MessageContentType::Other)
        }
        MessageContent::MessageVideoChatStarted(_) => (
            single_line(t!("message-video-chat-started")),
            MessageContentType::Other,
        ),
        MessageContent::MessageVideoChatEnded(ended) => {
            let text = if ended.duration > 0 {
                t!("message-video-chat-lasted", seconds = ended.duration)
            } else {
                t!("message-video-chat-ended").to_owned()
            };
            (single_line(text), MessageContentType::Other)
        }
        MessageContent::MessageVideoChatScheduled(scheduled) => (
            single_line(t!(
                "message-video-chat-scheduled",
                time = format_timestamp(scheduled.start_date)
            )),
            MessageContentType::Other,
        ),
        MessageContent::MessageInviteVideoChatParticipants(_) => (
            single_line(t!("message-invited-to-video-chat")),
            MessageContentType::Other,
        ),
        _ => (vec![Vec::new()], MessageContentType::Other),
    }
}

/// Extract a substring by character range (start..end). Used for entity segments.
fn text_slice_chars(text: &str, start: usize, end: usize) -> String {
    text.chars()
        .skip(start)
        .take(end.saturating_sub(start))
        .collect()
}

/// Style (and link target, for text links) of a TDLib text entity.
fn entity_style(entity: &TextEntityType) -> Option<(TextStyle, Option<String>)> {
    let style = match entity {
        TextEntityType::Italic => TextStyle::ITALIC,
        TextEntityType::Bold | TextEntityType::Hashtag | TextEntityType::Cashtag => TextStyle::BOLD,
        TextEntityType::Mention | TextEntityType::MentionName(_) => TextStyle::MENTION,
        TextEntityType::Url | TextEntityType::EmailAddress | TextEntityType::PhoneNumber => {
            TextStyle::LINK
        }
        TextEntityType::TextUrl(text_url) => {
            return Some((TextStyle::LINK, Some(text_url.url.clone())));
        }
        TextEntityType::Underline | TextEntityType::TonAddress | TextEntityType::BankCardNumber => {
            TextStyle::UNDERLINE
        }
        TextEntityType::Strikethrough => TextStyle::STRIKETHROUGH,
        TextEntityType::Code | TextEntityType::Pre | TextEntityType::PreCode(_) => TextStyle::CODE,
        TextEntityType::BlockQuote | TextEntityType::ExpandableBlockQuote => TextStyle::DIM,
        TextEntityType::Spoiler => TextStyle::SPOILER,
        TextEntityType::MediaTimestamp(_)
        | TextEntityType::DateTime(_)
        | TextEntityType::CustomEmoji(_)
        | TextEntityType::BotCommand => return None,
    };
    Some((style, None))
}

/// Char index of every UTF-16 offset in `text` (TDLib's entity offsets),
/// plus one past the end.
fn utf16_to_char_indices(text: &str) -> Vec<usize> {
    let mut indices = Vec::with_capacity(text.len() + 1);
    for (index, c) in text.chars().enumerate() {
        indices.extend(std::iter::repeat_n(index, c.len_utf16()));
    }
    indices.push(text.chars().count());
    indices
}

fn format_message_content(message: &FormattedText) -> Vec<TextLine> {
    let text = &message.text;
    let entities = &message.entities;

    if entities.is_empty() {
        // Newlines stay inside the span; renderers split them while wrapping
        return if text.is_empty() {
            Vec::new()
        } else {
            single_line(text.clone())
        };
    }

    // Disjoint segments (start, end, style, link target), in chars
    type Segment = (usize, usize, TextStyle, Option<String>);
    let chars = utf16_to_char_indices(text);
    let char_range = |offset: i32, length: i32| {
        let to_char = |utf16: usize| chars[utf16.min(chars.len() - 1)];
        let offset = usize::try_from(offset).unwrap_or(0);
        let length = usize::try_from(length).unwrap_or(0);
        (to_char(offset), to_char(offset.saturating_add(length)))
    };
    let mut segments: Vec<Segment> = entities
        .iter()
        .filter_map(|e| {
            let (start, end) = char_range(e.offset, e.length);
            entity_style(&e.r#type).map(|(style, url)| (start, end, style, url))
        })
        .collect();

    // Sort by start; merge overlapping (later segment wins for overlap).
    segments.sort_by_key(|(s, _, _, _)| *s);
    let mut disjoint: Vec<Segment> = Vec::new();
    for (start, end, style, url_override) in segments {
        if start >= end {
            continue;
        }
        if let Some(last) = disjoint.last_mut()
            && start < last.1
        {
            // Trim the previous segment so it doesn't overlap with this one
            last.1 = start;
        }
        disjoint.push((start, end, style, url_override));
    }

    // Pre/PreCode blocks (not inline code) get blank lines around them
    let code_blocks: Vec<(usize, usize)> = entities
        .iter()
        .filter(|e| matches!(e.r#type, TextEntityType::Pre | TextEntityType::PreCode(_)))
        .map(|e| char_range(e.offset, e.length))
        .collect();

    // Raw before first, styled(seg), raw between, ... raw after last.
    let char_count = text.chars().count();
    let mut spans: Vec<TextSpan> = Vec::new();
    let mut prev_end = 0usize;

    for (start, end, style, url) in disjoint {
        if start > prev_end {
            let raw_slice = text_slice_chars(text, prev_end, start);
            if !raw_slice.is_empty() {
                spans.push(TextSpan::plain(raw_slice));
            }
        }

        let mut content = text_slice_chars(text, start, end);

        if code_blocks.contains(&(start, end)) {
            if !spans.is_empty() {
                content = format!("\n{content}");
            }
            if end < char_count {
                content = format!("{content}\n");
            }
        }

        if !content.is_empty() {
            spans.push(TextSpan {
                url,
                ..TextSpan::styled(content, style)
            });
        }
        prev_end = end;
    }
    if prev_end < char_count {
        let raw_slice = text_slice_chars(text, prev_end, char_count);
        if !raw_slice.is_empty() {
            spans.push(TextSpan::plain(raw_slice));
        }
    }

    // All spans share one line; newlines within spans are handled by renderers
    vec![spans]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;
    use tgrs_core::open_chat::OpenChatMessageStore;

    fn sample_td_message(i: i64) -> tdlib_rs::types::Message {
        tdlib_rs::types::Message {
            id: i,
            sender_id: MessageSender::User(tdlib_rs::types::MessageSenderUser { user_id: 42 }),
            receiver_id: None,
            chat_id: 100,
            sending_state: None,
            scheduling_state: None,
            is_outgoing: false,
            is_pinned: false,
            is_from_offline: false,
            can_be_saved: true,
            has_timestamped_media: false,
            is_channel_post: false,
            is_paid_star_suggested_post: false,
            is_paid_gram_suggested_post: false,
            contains_unread_mention: false,
            contains_unread_poll_votes: false,
            date: 1_700_000_000 + i as i32,
            edit_date: 0,
            forward_info: None,
            import_info: None,
            interaction_info: None,
            unread_reactions: Vec::new(),
            fact_check: None,
            suggested_post_info: None,
            reply_to: None,
            topic_id: None,
            self_destruct_type: None,
            self_destruct_in: 0.0,
            auto_delete_in: 0.0,
            via_bot_user_id: 0,
            guest_bot_caller_id: None,
            sender_business_bot_user_id: 0,
            sender_boost_count: 0,
            sender_tag: String::new(),
            paid_message_star_count: 0,
            author_signature: String::new(),
            media_album_id: 0,
            effect_id: 0,
            restriction_info: None,
            summary_language_code: String::new(),
            content: MessageContent::MessageText(tdlib_rs::types::MessageText {
                text: FormattedText {
                    text: format!(
                        "Hello from Telegram benchmark message #{i} - checking wire serialization, model conversion, and store ingestion"
                    ),
                    entities: Vec::new(),
                },
                link_preview: None,
                link_preview_options: None,
            }),
            ephemeral_content: None,
            reply_markup: None,
        }
    }

    #[test]
    #[ignore = "performance benchmark; run with cargo test -p tgrs-tdlib --release -- bench_tdlib_pipeline --ignored --nocapture"]
    fn bench_tdlib_pipeline() {
        const N: usize = 1_000;
        let msgs: Vec<tdlib_rs::types::Message> = (1..=N as i64).map(sample_td_message).collect();

        // 1. JSON FFI encode (what crosses libtdjson boundary)
        let t0 = Instant::now();
        let encoded: Vec<Vec<u8>> = msgs
            .iter()
            .map(|m| serde_json::to_vec(m).unwrap())
            .collect();
        let encode_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let total_bytes: usize = encoded.iter().map(Vec::len).sum();

        // 2. JSON FFI decode (what arrives from libtdjson)
        let t1 = Instant::now();
        let decoded: Vec<tdlib_rs::types::Message> = encoded
            .iter()
            .map(|b| serde_json::from_slice(b).unwrap())
            .collect();
        let decode_ms = t1.elapsed().as_secs_f64() * 1000.0;

        // 3. Model conversion (TDLib Message -> MessageEntry)
        let t2 = Instant::now();
        let entries: Vec<MessageEntry> = decoded.iter().map(message_entry_from_td).collect();
        let convert_ms = t2.elapsed().as_secs_f64() * 1000.0;

        // 4. OpenChat insertion
        let t3 = Instant::now();
        let mut open = OpenChatMessageStore::new();
        open.insert_messages(entries);
        let store_ms = t3.elapsed().as_secs_f64() * 1000.0;
        assert!(!open.is_empty());

        println!(
            "BENCH tdlib-rs ({N} msgs): avg_wire_bytes={} encode={encode_ms:.3}ms decode={decode_ms:.3}ms convert={convert_ms:.3}ms store={store_ms:.3}ms total={:.3}ms",
            total_bytes / N,
            encode_ms + decode_ms + convert_ms + store_ms
        );
    }
}
