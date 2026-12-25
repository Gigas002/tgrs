//! Client-side data model: identifiers, messages and chat list rows.

pub mod activity;
/// Messages that should alert the user.
pub mod alert;
/// Chat list rows and chat kinds.
pub mod chat;
pub mod chat_command;
pub mod ids;
/// Inline bot queries (`@gif`, `@pic`, `@vid`) and results.
pub mod inline_query;
/// Messages, their text and media.
pub mod message;
pub mod moderation;
pub mod notification_settings;
pub mod privacy;
pub mod profile;
pub mod profile_edit;
pub mod session;
/// Official Telegram sponsored messages in channels.
pub mod sponsored;
/// Stickers and sticker sets.
pub mod sticker;
pub mod storage;
/// Plain copies of Telegram's enums.
pub mod td_enums;
/// Forum topics.
pub mod topic;
pub mod transfer;
pub mod username;

#[cfg(test)]
mod tests;

pub use activity::{ACTIVITY_TIMEOUT, ActivityKind, ChatActivity, activity_text};
pub use alert::MessageAlert;
pub use chat::{ChatFolderFilter, ChatKind, ChatListEntry, ChatState, PinMoveError, move_pinned};
pub use chat_command::ChatCommand;
pub use ids::{ChatId, MessageId};
pub use inline_query::{
    InlineBotResult, InlineQueryResponse, InlineResultKind, parse_inline_bot_query,
};
pub use message::{
    ForwardOrigin, GlobalSearchHit, LinkPreview, Media, MediaFile, MediaKind, MessageContentType,
    MessageEntry, Reaction, ReplyReturnStack, SharedMediaFilter, TextLine, TextSpan, TextStyle,
    format_duration, format_short_timestamp, format_short_timestamp_on, format_size,
    format_timestamp, format_timestamp_on, local_time, one_line,
};
pub use moderation::{BlockedSender, ReportOption, ReportStep};
pub use notification_settings::{
    ChatSettings, MUTE_FOREVER, NotificationOption, NotificationScope, NotificationSettings,
    NotificationTarget, ScopeSettings,
};
pub use privacy::{
    Audience, Exception, OtherPrivacyRule, PrivacyRules, PrivacySetting, PrivacySettings,
};
pub use profile::{MemberPreview, Profile, ProfileSource};
pub use profile_edit::{ProfileChange, ProfileEdit, ProfileField, profile_change_failure};
pub use session::{DeviceKind, SessionEntry, SignInAlert};
pub use sponsored::SponsoredMessage;
pub use sticker::{StickerEntry, StickerSetEntry};
pub use storage::{ChatStorage, StorageUsage};
pub use td_enums::{
    TdChatList, TdMessageReplyTo, TdMessageReplyToMessage, TdMessageReplyToStory, TdMessageSender,
};
pub use topic::TopicEntry;
pub use transfer::{Transfer, TransferPurpose, TransferState};
pub use username::parse_username;
