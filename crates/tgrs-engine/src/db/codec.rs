//! Lossless serde codecs for persisting `tgrs-core` domain records in `engine.db`.
//!
//! Keeping serialization DTOs here decouples the on-disk schema from `tgrs-core`'s
//! in-memory structs and allows future schema evolution without breaking callers.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use tgrs_core::model::{
    ChatPeerKind, ChatPosition, ChatRecord, EntityTarget, ForwardOrigin, InlineButton,
    InlineButtonAction, LinkPreview, Media, MediaFile, MediaKind, MessageContact,
    MessageContentType, MessageEntry, Reaction, ReplyMarkup, Sound, TdChatList, TdMessageReplyTo,
    TdMessageReplyToMessage, TdMessageReplyToStory, TdMessageSender, TextLine, TextSpan, TextStyle,
    TopicEntry, UserKind, UserRecord, UserStatusKind,
};
use zeroize::Zeroizing;

use crate::keyring_crypto;

use super::DbError;

/// Prefix for AEAD-sealed JSON payloads stored in `TEXT` columns of `engine.db`.
const SEALED_JSON_PREFIX: &str = "TGRSENC1:";

pub(crate) fn chat_aad(chat_id: i64) -> Vec<u8> {
    format!("tgrs-db:chat:v1:{chat_id}").into_bytes()
}

pub(crate) fn user_aad(user_id: i64) -> Vec<u8> {
    format!("tgrs-db:user:v1:{user_id}").into_bytes()
}

pub(crate) fn topic_aad(chat_id: i64, topic_id: i32) -> Vec<u8> {
    format!("tgrs-db:topic:v1:{chat_id}:{topic_id}").into_bytes()
}

pub(crate) fn message_aad(chat_id: i64, message_id: i64) -> Vec<u8> {
    format!("tgrs-db:msg:v1:{chat_id}:{message_id}").into_bytes()
}

pub(crate) fn send_queue_aad(local_id: i64) -> Vec<u8> {
    format!("tgrs-db:sendq:v1:{local_id}").into_bytes()
}

/// Seals a JSON payload with `ChaCha20-Poly1305` when `key` is non-empty.
/// When `key` is empty (no-keychain / plaintext mode), stores raw JSON.
pub(crate) fn seal_record_json(key: &str, aad: &[u8], json: &str) -> Result<String, DbError> {
    if key.is_empty() {
        return Ok(json.to_owned());
    }
    let blob = keyring_crypto::seal(key, aad, json.as_bytes())?;
    let mut out = String::with_capacity(SEALED_JSON_PREFIX.len() + blob.len() * 4 / 3 + 4);
    out.push_str(SEALED_JSON_PREFIX);
    STANDARD.encode_string(&blob, &mut out);
    Ok(out)
}

/// Opens a JSON payload sealed by [`seal_record_json`] (or returns legacy plaintext JSON as-is).
pub(crate) fn open_record_json(
    key: &str,
    aad: &[u8],
    stored: &str,
) -> Result<Zeroizing<String>, DbError> {
    let Some(b64) = stored.strip_prefix(SEALED_JSON_PREFIX) else {
        return Ok(Zeroizing::new(stored.to_owned()));
    };
    let blob = STANDARD
        .decode(b64)
        .map_err(|_| DbError::Crypto(keyring_crypto::CryptoError::InvalidFormat))?;
    let plain = keyring_crypto::open(key, aad, &blob)?;
    let text = String::from_utf8(plain.to_vec())
        .map_err(|e| DbError::Codec(format!("decrypted record is not valid UTF-8: {e}")))?;
    Ok(Zeroizing::new(text))
}

/// Re-seals a stored JSON payload from `old_key` to `new_key` under `aad`.
pub(crate) fn rotate_record_json(
    old_key: &str,
    new_key: &str,
    aad: &[u8],
    stored: &str,
) -> Result<String, DbError> {
    let plain = open_record_json(old_key, aad, stored)?;
    seal_record_json(new_key, aad, &plain)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct StoredTextStyle {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub dim: bool,
    pub code: bool,
    pub link: bool,
    pub mention: bool,
    pub spoiler: bool,
}

impl From<TextStyle> for StoredTextStyle {
    fn from(s: TextStyle) -> Self {
        Self {
            bold: s.bold,
            italic: s.italic,
            underline: s.underline,
            strikethrough: s.strikethrough,
            dim: s.dim,
            code: s.code,
            link: s.link,
            mention: s.mention,
            spoiler: s.spoiler,
        }
    }
}

impl From<StoredTextStyle> for TextStyle {
    fn from(s: StoredTextStyle) -> Self {
        Self {
            bold: s.bold,
            italic: s.italic,
            underline: s.underline,
            strikethrough: s.strikethrough,
            dim: s.dim,
            code: s.code,
            link: s.link,
            mention: s.mention,
            spoiler: s.spoiler,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) enum StoredEntityTarget {
    Url(String),
    Email(String),
    Phone(String),
    Mention(String),
    Hashtag(String),
    BotCommand(String),
    FormattedDate(i32),
}

impl From<&EntityTarget> for StoredEntityTarget {
    fn from(t: &EntityTarget) -> Self {
        match t {
            EntityTarget::Url(u) => Self::Url(u.clone()),
            EntityTarget::Email(e) => Self::Email(e.clone()),
            EntityTarget::Phone(p) => Self::Phone(p.clone()),
            EntityTarget::Mention(m) => Self::Mention(m.clone()),
            EntityTarget::Hashtag(h) => Self::Hashtag(h.clone()),
            EntityTarget::BotCommand(c) => Self::BotCommand(c.clone()),
            EntityTarget::FormattedDate(ts) => Self::FormattedDate(*ts),
        }
    }
}

impl From<StoredEntityTarget> for EntityTarget {
    fn from(t: StoredEntityTarget) -> Self {
        match t {
            StoredEntityTarget::Url(u) => Self::Url(u),
            StoredEntityTarget::Email(e) => Self::Email(e),
            StoredEntityTarget::Phone(p) => Self::Phone(p),
            StoredEntityTarget::Mention(m) => Self::Mention(m),
            StoredEntityTarget::Hashtag(h) => Self::Hashtag(h),
            StoredEntityTarget::BotCommand(c) => Self::BotCommand(c),
            StoredEntityTarget::FormattedDate(ts) => Self::FormattedDate(ts),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct StoredTextSpan {
    pub text: String,
    pub style: StoredTextStyle,
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<StoredEntityTarget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code_language: Option<String>,
    #[serde(default)]
    pub quote_expandable: bool,
}

impl From<&TextSpan> for StoredTextSpan {
    fn from(s: &TextSpan) -> Self {
        Self {
            text: s.text.clone(),
            style: s.style.into(),
            url: s.url.clone(),
            target: s.target.as_ref().map(Into::into),
            code_language: s.code_language.clone(),
            quote_expandable: s.quote_expandable,
        }
    }
}

impl From<StoredTextSpan> for TextSpan {
    fn from(s: StoredTextSpan) -> Self {
        Self {
            text: s.text,
            style: s.style.into(),
            url: s.url,
            target: s.target.map(Into::into),
            code_language: s.code_language,
            quote_expandable: s.quote_expandable,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct StoredMediaFile {
    pub id: i32,
    pub local_path: String,
    pub is_downloaded: bool,
    pub size: i64,
}

impl From<&MediaFile> for StoredMediaFile {
    fn from(f: &MediaFile) -> Self {
        Self {
            id: f.id,
            local_path: f.local_path.clone(),
            is_downloaded: f.is_downloaded,
            size: f.size,
        }
    }
}

impl From<StoredMediaFile> for MediaFile {
    fn from(f: StoredMediaFile) -> Self {
        Self {
            id: f.id,
            local_path: f.local_path,
            is_downloaded: f.is_downloaded,
            size: f.size,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(crate) enum StoredMediaKind {
    Photo,
    Video,
    Animation,
    Audio,
    Voice,
    VideoNote,
    Sticker,
    Document,
}

impl From<MediaKind> for StoredMediaKind {
    fn from(k: MediaKind) -> Self {
        match k {
            MediaKind::Photo => Self::Photo,
            MediaKind::Video => Self::Video,
            MediaKind::Animation => Self::Animation,
            MediaKind::Audio => Self::Audio,
            MediaKind::Voice => Self::Voice,
            MediaKind::VideoNote => Self::VideoNote,
            MediaKind::Sticker => Self::Sticker,
            MediaKind::Document => Self::Document,
        }
    }
}

impl From<StoredMediaKind> for MediaKind {
    fn from(k: StoredMediaKind) -> Self {
        match k {
            StoredMediaKind::Photo => Self::Photo,
            StoredMediaKind::Video => Self::Video,
            StoredMediaKind::Animation => Self::Animation,
            StoredMediaKind::Audio => Self::Audio,
            StoredMediaKind::Voice => Self::Voice,
            StoredMediaKind::VideoNote => Self::VideoNote,
            StoredMediaKind::Sticker => Self::Sticker,
            StoredMediaKind::Document => Self::Document,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct StoredMedia {
    pub kind: StoredMediaKind,
    pub file: StoredMediaFile,
    pub file_name: String,
    pub mime_type: String,
    pub duration_secs: i32,
    pub width: i32,
    pub height: i32,
    pub minithumbnail: Option<String>,
    pub preview: Option<StoredMediaFile>,
    pub thumbnail: Option<StoredMediaFile>,
    #[serde(default)]
    pub sound: Option<StoredSound>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct StoredSound {
    pub title: String,
    pub waveform: Vec<u8>,
}

impl From<&Sound> for StoredSound {
    fn from(s: &Sound) -> Self {
        Self {
            title: s.title.clone(),
            waveform: s.waveform.clone(),
        }
    }
}

impl From<StoredSound> for Sound {
    fn from(s: StoredSound) -> Self {
        Self {
            title: s.title,
            waveform: s.waveform,
        }
    }
}

impl From<&Media> for StoredMedia {
    fn from(m: &Media) -> Self {
        Self {
            kind: m.kind.into(),
            file: (&m.file).into(),
            file_name: m.file_name.clone(),
            mime_type: m.mime_type.clone(),
            duration_secs: m.duration_secs,
            width: m.width,
            height: m.height,
            minithumbnail: m.minithumbnail.clone(),
            preview: m.preview.as_ref().map(Into::into),
            thumbnail: m.thumbnail.as_ref().map(Into::into),
            sound: m.sound.as_deref().map(Into::into),
        }
    }
}

impl From<StoredMedia> for Media {
    fn from(m: StoredMedia) -> Self {
        Self {
            kind: m.kind.into(),
            file: m.file.into(),
            file_name: m.file_name,
            mime_type: m.mime_type,
            duration_secs: m.duration_secs,
            width: m.width,
            height: m.height,
            minithumbnail: m.minithumbnail,
            preview: m.preview.map(Into::into),
            thumbnail: m.thumbnail.map(Into::into),
            sound: m.sound.map(|sound| Box::new(sound.into())),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) enum StoredContentType {
    Text,
    Media(Box<StoredMedia>),
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct StoredLinkPreview {
    pub url: String,
    pub site_name: String,
    pub title: String,
    pub description: String,
    pub thumbnail: Option<StoredMediaFile>,
    pub show_large_media: bool,
}

impl From<&LinkPreview> for StoredLinkPreview {
    fn from(p: &LinkPreview) -> Self {
        Self {
            url: p.url.clone(),
            site_name: p.site_name.clone(),
            title: p.title.clone(),
            description: p.description.clone(),
            thumbnail: p.thumbnail.as_ref().map(Into::into),
            show_large_media: p.show_large_media,
        }
    }
}

impl From<StoredLinkPreview> for LinkPreview {
    fn from(p: StoredLinkPreview) -> Self {
        Self {
            url: p.url,
            site_name: p.site_name,
            title: p.title,
            description: p.description,
            thumbnail: p.thumbnail.map(Into::into),
            show_large_media: p.show_large_media,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) enum StoredSender {
    User(i64),
    Chat(i64),
}

impl From<TdMessageSender> for StoredSender {
    fn from(s: TdMessageSender) -> Self {
        match s {
            TdMessageSender::User(id) => Self::User(id),
            TdMessageSender::Chat(id) => Self::Chat(id),
        }
    }
}

impl From<StoredSender> for TdMessageSender {
    fn from(s: StoredSender) -> Self {
        match s {
            StoredSender::User(id) => Self::User(id),
            StoredSender::Chat(id) => Self::Chat(id),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) enum StoredForwardOrigin {
    User(i64),
    HiddenUser(String),
    Chat { chat_id: i64, signature: String },
    Channel { chat_id: i64, signature: String },
}

impl From<&ForwardOrigin> for StoredForwardOrigin {
    fn from(o: &ForwardOrigin) -> Self {
        match o {
            ForwardOrigin::User(id) => Self::User(*id),
            ForwardOrigin::HiddenUser(name) => Self::HiddenUser(name.clone()),
            ForwardOrigin::Chat { chat_id, signature } => Self::Chat {
                chat_id: *chat_id,
                signature: signature.clone(),
            },
            ForwardOrigin::Channel { chat_id, signature } => Self::Channel {
                chat_id: *chat_id,
                signature: signature.clone(),
            },
        }
    }
}

impl From<StoredForwardOrigin> for ForwardOrigin {
    fn from(o: StoredForwardOrigin) -> Self {
        match o {
            StoredForwardOrigin::User(id) => Self::User(id),
            StoredForwardOrigin::HiddenUser(name) => Self::HiddenUser(name),
            StoredForwardOrigin::Chat { chat_id, signature } => Self::Chat { chat_id, signature },
            StoredForwardOrigin::Channel { chat_id, signature } => {
                Self::Channel { chat_id, signature }
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) enum StoredReplyTo {
    Message {
        chat_id: i64,
        message_id: i64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        quote: Option<String>,
    },
    Story {
        story_sender_chat_id: i64,
        story_id: i32,
    },
}

impl From<&TdMessageReplyTo> for StoredReplyTo {
    fn from(r: &TdMessageReplyTo) -> Self {
        match r {
            TdMessageReplyTo::Message(m) => Self::Message {
                chat_id: m.chat_id,
                message_id: m.message_id,
                quote: m.quote.clone(),
            },
            TdMessageReplyTo::Story(s) => Self::Story {
                story_sender_chat_id: s.story_sender_chat_id,
                story_id: s.story_id,
            },
        }
    }
}

impl From<StoredReplyTo> for TdMessageReplyTo {
    fn from(r: StoredReplyTo) -> Self {
        match r {
            StoredReplyTo::Message {
                chat_id,
                message_id,
                quote,
            } => Self::Message(TdMessageReplyToMessage {
                chat_id,
                message_id,
                quote,
            }),
            StoredReplyTo::Story {
                story_sender_chat_id,
                story_id,
            } => Self::Story(TdMessageReplyToStory {
                story_sender_chat_id,
                story_id,
            }),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct StoredReaction {
    pub emoji: String,
    pub count: i32,
    pub chosen: bool,
}

impl From<&Reaction> for StoredReaction {
    fn from(r: &Reaction) -> Self {
        Self {
            emoji: r.emoji.clone(),
            count: r.count,
            chosen: r.chosen,
        }
    }
}

impl From<StoredReaction> for Reaction {
    fn from(r: StoredReaction) -> Self {
        Self {
            emoji: r.emoji,
            count: r.count,
            chosen: r.chosen,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct StoredMessageContact {
    pub phone_number: String,
    pub first_name: String,
    pub last_name: String,
    pub user_id: i64,
}

impl From<&MessageContact> for StoredMessageContact {
    fn from(c: &MessageContact) -> Self {
        Self {
            phone_number: c.phone_number.clone(),
            first_name: c.first_name.clone(),
            last_name: c.last_name.clone(),
            user_id: c.user_id,
        }
    }
}

impl From<StoredMessageContact> for MessageContact {
    fn from(c: StoredMessageContact) -> Self {
        Self {
            phone_number: c.phone_number,
            first_name: c.first_name,
            last_name: c.last_name,
            user_id: c.user_id,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) enum StoredInlineButtonAction {
    Callback(Vec<u8>),
    Url(String),
    CopyText(String),
    SwitchInline { query: String, same_peer: bool },
}

impl From<&InlineButtonAction> for StoredInlineButtonAction {
    fn from(a: &InlineButtonAction) -> Self {
        match a {
            InlineButtonAction::Callback(data) => Self::Callback(data.clone()),
            InlineButtonAction::Url(u) => Self::Url(u.clone()),
            InlineButtonAction::CopyText(t) => Self::CopyText(t.clone()),
            InlineButtonAction::SwitchInline { query, same_peer } => Self::SwitchInline {
                query: query.clone(),
                same_peer: *same_peer,
            },
        }
    }
}

impl From<StoredInlineButtonAction> for InlineButtonAction {
    fn from(a: StoredInlineButtonAction) -> Self {
        match a {
            StoredInlineButtonAction::Callback(data) => Self::Callback(data),
            StoredInlineButtonAction::Url(u) => Self::Url(u),
            StoredInlineButtonAction::CopyText(t) => Self::CopyText(t),
            StoredInlineButtonAction::SwitchInline { query, same_peer } => {
                Self::SwitchInline { query, same_peer }
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct StoredInlineButton {
    pub text: String,
    pub action: StoredInlineButtonAction,
}

impl From<&InlineButton> for StoredInlineButton {
    fn from(b: &InlineButton) -> Self {
        Self {
            text: b.text.clone(),
            action: (&b.action).into(),
        }
    }
}

impl From<StoredInlineButton> for InlineButton {
    fn from(b: StoredInlineButton) -> Self {
        Self {
            text: b.text,
            action: b.action.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) enum StoredReplyMarkup {
    Inline(Vec<Vec<StoredInlineButton>>),
    Reply {
        rows: Vec<Vec<String>>,
        one_time: bool,
        placeholder: String,
    },
    Remove,
}

impl From<&ReplyMarkup> for StoredReplyMarkup {
    fn from(m: &ReplyMarkup) -> Self {
        match m {
            ReplyMarkup::InlineKeyboard(rows) => Self::Inline(
                rows.iter()
                    .map(|row| row.iter().map(Into::into).collect())
                    .collect(),
            ),
            ReplyMarkup::ReplyKeyboard {
                rows,
                one_time,
                placeholder,
            } => Self::Reply {
                rows: rows.clone(),
                one_time: *one_time,
                placeholder: placeholder.clone(),
            },
            ReplyMarkup::RemoveKeyboard => Self::Remove,
        }
    }
}

impl From<StoredReplyMarkup> for ReplyMarkup {
    fn from(m: StoredReplyMarkup) -> Self {
        match m {
            StoredReplyMarkup::Inline(rows) => Self::InlineKeyboard(
                rows.into_iter()
                    .map(|row| row.into_iter().map(Into::into).collect())
                    .collect(),
            ),
            StoredReplyMarkup::Reply {
                rows,
                one_time,
                placeholder,
            } => Self::ReplyKeyboard {
                rows,
                one_time,
                placeholder,
            },
            StoredReplyMarkup::Remove => Self::RemoveKeyboard,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct StoredMessage {
    pub id: i64,
    pub sender: StoredSender,
    pub content: Vec<Vec<StoredTextSpan>>,
    pub content_type: StoredContentType,
    pub link_preview: Option<Box<StoredLinkPreview>>,
    pub forward_origin: Option<StoredForwardOrigin>,
    pub reply_to: Option<StoredReplyTo>,
    pub timestamp: i32,
    pub is_edited: bool,
    pub is_pinned: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_unheard: bool,
    pub reactions: Vec<StoredReaction>,
    pub can_be_forwarded: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_album_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact: Option<StoredMessageContact>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_markup: Option<StoredReplyMarkup>,
}

impl From<&MessageEntry> for StoredMessage {
    fn from(m: &MessageEntry) -> Self {
        let content_type = match m.content_type() {
            MessageContentType::Text => StoredContentType::Text,
            MessageContentType::Media(media) => StoredContentType::Media(Box::new(media.into())),
            MessageContentType::Other => StoredContentType::Other,
        };
        Self {
            id: m.id(),
            sender: m.sender().into(),
            content: m
                .content()
                .iter()
                .map(|line| line.iter().map(Into::into).collect())
                .collect(),
            content_type,
            link_preview: m.link_preview().map(|p| Box::new(p.into())),
            forward_origin: m.forward_origin().map(Into::into),
            reply_to: m.reply_to().map(Into::into),
            timestamp: m.timestamp(),
            is_edited: m.is_edited(),
            is_pinned: m.is_pinned(),
            is_unheard: m.is_unheard(),
            reactions: m.reactions().iter().map(Into::into).collect(),
            can_be_forwarded: m.can_be_forwarded(),
            expires_at: m.expires_at(),
            media_album_id: m.media_album_id(),
            contact: m.contact().map(Into::into),
            reply_markup: m.reply_markup().map(Into::into),
        }
    }
}

impl From<StoredMessage> for MessageEntry {
    fn from(m: StoredMessage) -> Self {
        let content: Vec<TextLine> = m
            .content
            .into_iter()
            .map(|line| line.into_iter().map(Into::into).collect())
            .collect();
        let content_type = match m.content_type {
            StoredContentType::Text => MessageContentType::Text,
            StoredContentType::Media(media) => MessageContentType::Media((*media).into()),
            StoredContentType::Other => MessageContentType::Other,
        };
        MessageEntry::from_parts(
            m.id,
            m.sender.into(),
            content,
            content_type,
            m.link_preview.map(|p| Box::new((*p).into())),
            m.reply_to.map(Into::into),
            m.timestamp,
            m.is_edited,
            m.is_pinned,
            m.reactions.into_iter().map(Into::into).collect(),
            m.can_be_forwarded,
        )
        .with_forward_origin(m.forward_origin.map(Into::into))
        .with_unheard(m.is_unheard)
        .with_expires_at(m.expires_at)
        .with_media_album_id(m.media_album_id)
        .with_contact(m.contact.map(Into::into))
        .with_reply_markup(m.reply_markup.map(Into::into))
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(crate) enum StoredChatList {
    Main,
    Archive,
    Folder(i32),
}

impl From<TdChatList> for StoredChatList {
    fn from(l: TdChatList) -> Self {
        match l {
            TdChatList::Main => Self::Main,
            TdChatList::Archive => Self::Archive,
            TdChatList::Folder(id) => Self::Folder(id),
        }
    }
}

impl From<StoredChatList> for TdChatList {
    fn from(l: StoredChatList) -> Self {
        match l {
            StoredChatList::Main => Self::Main,
            StoredChatList::Archive => Self::Archive,
            StoredChatList::Folder(id) => Self::Folder(id),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct StoredChatPosition {
    pub list: StoredChatList,
    pub order: i64,
    pub is_pinned: bool,
}

impl From<&ChatPosition> for StoredChatPosition {
    fn from(p: &ChatPosition) -> Self {
        Self {
            list: p.list.into(),
            order: p.order,
            is_pinned: p.is_pinned,
        }
    }
}

impl From<StoredChatPosition> for ChatPosition {
    fn from(p: StoredChatPosition) -> Self {
        Self {
            list: p.list.into(),
            order: p.order,
            is_pinned: p.is_pinned,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(crate) enum StoredPeerKind {
    Private { user_id: i64 },
    BasicGroup { group_id: i64 },
    Supergroup { group_id: i64, is_channel: bool },
}

impl From<ChatPeerKind> for StoredPeerKind {
    fn from(p: ChatPeerKind) -> Self {
        match p {
            ChatPeerKind::Private { user_id } | ChatPeerKind::Secret { user_id, .. } => {
                Self::Private { user_id }
            }
            ChatPeerKind::BasicGroup { group_id } => Self::BasicGroup { group_id },
            ChatPeerKind::Supergroup {
                group_id,
                is_channel,
            } => Self::Supergroup {
                group_id,
                is_channel,
            },
        }
    }
}

impl From<StoredPeerKind> for ChatPeerKind {
    fn from(p: StoredPeerKind) -> Self {
        match p {
            StoredPeerKind::Private { user_id } => Self::Private { user_id },
            StoredPeerKind::BasicGroup { group_id } => Self::BasicGroup { group_id },
            StoredPeerKind::Supergroup {
                group_id,
                is_channel,
            } => Self::Supergroup {
                group_id,
                is_channel,
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct StoredChat {
    pub id: i64,
    pub title: String,
    pub peer: StoredPeerKind,
    pub photo: Option<StoredMediaFile>,
    pub last_message: Option<StoredMessage>,
    pub positions: Vec<StoredChatPosition>,
    pub last_read_inbox_message_id: i64,
    pub last_read_outbox_message_id: i64,
    pub unread_count: i32,
    pub unread_mention_count: i32,
    #[serde(default)]
    pub unread_reaction_count: i32,
    pub is_marked_as_unread: bool,
    pub is_muted: bool,
    pub is_blocked: bool,
    pub can_be_deleted_only_for_self: bool,
    pub can_be_deleted_for_all_users: bool,
    pub draft: String,
}

impl From<&ChatRecord> for StoredChat {
    fn from(c: &ChatRecord) -> Self {
        Self {
            id: c.id,
            title: c.title.clone(),
            peer: c.peer.into(),
            photo: c.photo.as_ref().map(Into::into),
            last_message: c.last_message.as_ref().map(Into::into),
            positions: c.positions.iter().map(Into::into).collect(),
            last_read_inbox_message_id: c.last_read_inbox_message_id,
            last_read_outbox_message_id: c.last_read_outbox_message_id,
            unread_count: c.unread_count,
            unread_mention_count: c.unread_mention_count,
            unread_reaction_count: c.unread_reaction_count,
            is_marked_as_unread: c.is_marked_as_unread,
            is_muted: c.is_muted,
            is_blocked: c.is_blocked,
            can_be_deleted_only_for_self: c.can_be_deleted_only_for_self,
            can_be_deleted_for_all_users: c.can_be_deleted_for_all_users,
            draft: c.draft.clone(),
        }
    }
}

impl From<StoredChat> for ChatRecord {
    fn from(c: StoredChat) -> Self {
        Self {
            id: c.id,
            title: c.title,
            peer: c.peer.into(),
            photo: c.photo.map(Into::into),
            last_message: c.last_message.map(Into::into),
            positions: c.positions.into_iter().map(Into::into).collect(),
            last_read_inbox_message_id: c.last_read_inbox_message_id,
            last_read_outbox_message_id: c.last_read_outbox_message_id,
            unread_count: c.unread_count,
            unread_mention_count: c.unread_mention_count,
            unread_reaction_count: c.unread_reaction_count,
            is_marked_as_unread: c.is_marked_as_unread,
            is_muted: c.is_muted,
            is_blocked: c.is_blocked,
            can_be_deleted_only_for_self: c.can_be_deleted_only_for_self,
            can_be_deleted_for_all_users: c.can_be_deleted_for_all_users,
            draft: c.draft,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(crate) enum StoredUserStatus {
    Empty,
    Online { expires: i32 },
    Offline { was_online: i32 },
    Recently,
    LastWeek,
    LastMonth,
}

impl From<UserStatusKind> for StoredUserStatus {
    fn from(s: UserStatusKind) -> Self {
        match s {
            UserStatusKind::Empty => Self::Empty,
            UserStatusKind::Online { expires } => Self::Online { expires },
            UserStatusKind::Offline { was_online } => Self::Offline { was_online },
            UserStatusKind::Recently => Self::Recently,
            UserStatusKind::LastWeek => Self::LastWeek,
            UserStatusKind::LastMonth => Self::LastMonth,
        }
    }
}

impl From<StoredUserStatus> for UserStatusKind {
    fn from(s: StoredUserStatus) -> Self {
        match s {
            StoredUserStatus::Empty => Self::Empty,
            StoredUserStatus::Online { expires } => Self::Online { expires },
            StoredUserStatus::Offline { was_online } => Self::Offline { was_online },
            StoredUserStatus::Recently => Self::Recently,
            StoredUserStatus::LastWeek => Self::LastWeek,
            StoredUserStatus::LastMonth => Self::LastMonth,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(crate) enum StoredUserKind {
    Regular,
    Bot,
    Deleted,
    Unknown,
}

impl From<UserKind> for StoredUserKind {
    fn from(k: UserKind) -> Self {
        match k {
            UserKind::Regular => Self::Regular,
            UserKind::Bot => Self::Bot,
            UserKind::Deleted => Self::Deleted,
            UserKind::Unknown => Self::Unknown,
        }
    }
}

impl From<StoredUserKind> for UserKind {
    fn from(k: StoredUserKind) -> Self {
        match k {
            StoredUserKind::Regular => Self::Regular,
            StoredUserKind::Bot => Self::Bot,
            StoredUserKind::Deleted => Self::Deleted,
            StoredUserKind::Unknown => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct StoredUser {
    pub id: i64,
    pub first_name: String,
    pub last_name: String,
    pub active_usernames: Vec<String>,
    pub editable_username: String,
    pub phone_number: String,
    pub status: StoredUserStatus,
    pub kind: StoredUserKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub photo: Option<StoredMediaFile>,
}

impl From<&UserRecord> for StoredUser {
    fn from(u: &UserRecord) -> Self {
        Self {
            id: u.id,
            first_name: u.first_name.clone(),
            last_name: u.last_name.clone(),
            active_usernames: u.active_usernames.clone(),
            editable_username: u.editable_username.clone(),
            phone_number: u.phone_number.clone(),
            status: u.status.into(),
            kind: u.kind.into(),
            photo: u.photo.as_ref().map(Into::into),
        }
    }
}

impl From<StoredUser> for UserRecord {
    fn from(u: StoredUser) -> Self {
        Self {
            id: u.id,
            first_name: u.first_name,
            last_name: u.last_name,
            active_usernames: u.active_usernames,
            editable_username: u.editable_username,
            phone_number: u.phone_number,
            status: u.status.into(),
            kind: u.kind.into(),
            photo: u.photo.map(Into::into),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct StoredTopic {
    pub chat_id: i64,
    pub topic_id: i32,
    pub name: String,
    pub order: i64,
    pub last_message: Option<StoredMessage>,
    pub is_pinned: bool,
    pub is_general: bool,
    pub is_closed: bool,
    pub is_hidden: bool,
    pub unread_count: i32,
    pub unread_mention_count: i32,
    pub last_read_inbox_message_id: i64,
    pub last_read_outbox_message_id: i64,
    pub is_muted: bool,
    pub draft: String,
}

impl From<&TopicEntry> for StoredTopic {
    fn from(t: &TopicEntry) -> Self {
        Self {
            chat_id: t.chat_id,
            topic_id: t.topic_id,
            name: t.name.clone(),
            order: t.order,
            last_message: t.last_message.as_ref().map(Into::into),
            is_pinned: t.is_pinned,
            is_general: t.is_general,
            is_closed: t.is_closed,
            is_hidden: t.is_hidden,
            unread_count: t.unread_count,
            unread_mention_count: t.unread_mention_count,
            last_read_inbox_message_id: t.last_read_inbox_message_id,
            last_read_outbox_message_id: t.last_read_outbox_message_id,
            is_muted: t.is_muted,
            draft: t.draft.clone(),
        }
    }
}

impl From<StoredTopic> for TopicEntry {
    fn from(t: StoredTopic) -> Self {
        Self {
            chat_id: t.chat_id,
            topic_id: t.topic_id,
            name: t.name,
            order: t.order,
            last_message: t.last_message.map(Into::into),
            is_pinned: t.is_pinned,
            is_general: t.is_general,
            is_closed: t.is_closed,
            is_hidden: t.is_hidden,
            unread_count: t.unread_count,
            unread_mention_count: t.unread_mention_count,
            last_read_inbox_message_id: t.last_read_inbox_message_id,
            last_read_outbox_message_id: t.last_read_outbox_message_id,
            is_muted: t.is_muted,
            draft: t.draft,
        }
    }
}

pub(crate) fn chat_list_orders(chat: &ChatRecord) -> (i64, i64) {
    let main = chat
        .positions
        .iter()
        .find(|p| p.list == TdChatList::Main)
        .map_or(0, |p| p.order);
    let archive = chat
        .positions
        .iter()
        .find(|p| p.list == TdChatList::Archive)
        .map_or(0, |p| p.order);
    (main, archive)
}
