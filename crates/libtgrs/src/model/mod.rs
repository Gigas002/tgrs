//! Client-side data model: identifiers, messages and chat list rows.

pub mod activity;
/// Messages that should alert the user.
pub mod alert;
/// Chat list rows and chat kinds.
pub mod chat;
pub mod draft;
pub mod ids;
/// Inline bot queries (`@gif`, `@pic`, `@vid`) and results.
pub mod inline_query;
/// Messages, their text and media.
pub mod message;
pub mod moderation;
pub mod notification_settings;
/// A chat's place in a chat list.
pub mod ordered_chat;
pub mod privacy;
pub mod profile;
pub mod profile_edit;
pub mod session;
/// Stickers and sticker sets.
pub mod sticker;
pub mod storage;
/// Plain copies of TDLib's enums.
pub mod td_enums;
/// Forum topics.
pub mod topic;
pub mod transfer;
pub mod username;

#[cfg(test)]
mod tests;

pub use activity::{ACTIVITY_TIMEOUT, ActivityKind, ChatActivity, activity_text};
pub use alert::MessageAlert;
pub use chat::{ChatKind, ChatListEntry, ChatState, PinMoveError, move_pinned};
pub use draft::{draft_text, text_draft};
pub use ids::{ChatId, MessageId};
pub use inline_query::{
    InlineBotResult, InlineQueryResponse, InlineResultKind, parse_inline_bot_query,
};
pub use message::{
    LinkPreview, Media, MediaFile, MediaKind, MessageContentType, MessageEntry, Reaction,
    SharedMediaFilter, TextLine, TextSpan, TextStyle, format_duration, format_short_timestamp,
    format_short_timestamp_on, format_size, format_timestamp, format_timestamp_on, local_time,
    reaction_emoji,
};
pub use moderation::{BlockedSender, ReportOption, ReportStep};
pub use notification_settings::{
    ChatSettings, NotificationOption, NotificationScope, NotificationSettings, NotificationTarget,
    ScopeSettings, apply_chat_option, apply_scope_option,
};
pub use ordered_chat::OrderedChat;
pub use privacy::{Audience, Exception, PrivacyRules, PrivacySetting, PrivacySettings};
pub use profile::{Profile, ProfileSource};
pub use profile_edit::{ProfileChange, ProfileEdit, ProfileField, profile_change_failure};
pub use session::{DeviceKind, SessionEntry, SignInAlert, session_entries};
pub use sticker::{StickerEntry, StickerSetEntry};
pub use storage::{ChatStorage, StorageUsage};
pub use td_enums::{TdChatList, TdMessageReplyTo, TdMessageReplyToMessage, TdMessageSender};
pub use topic::TopicEntry;
pub use transfer::{Transfer, TransferPurpose, TransferState};
pub use username::parse_username;
