//! Client-side data model: identifiers, messages and chat list rows.

pub mod activity;
/// Messages that should alert the user.
pub mod alert;
/// Bot inline/reply keyboards and callback answers.
pub mod bot;
/// Chat list rows and chat kinds.
pub mod chat;
pub mod chat_command;
/// Cloud themes and cloud theme editor drafts.
pub mod cloud_theme;
/// Telegram contacts book and shared contact cards.
pub mod contact;
/// Backend-neutral client error type.
pub mod error;
/// Extended profile tools (web sessions, birthday, personal channel, accent color).
pub mod extended_profile;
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
/// Scheduled messages and local message stash.
pub mod schedule;
/// Sending options and album grouping rules.
pub mod send;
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
/// Timed mute, message auto-delete TTL, account self-destruct TTL, and read participants.
pub mod ttl;
/// Backend-neutral user and presence types.
pub mod user;
pub mod username;

#[cfg(test)]
mod tests;

pub use activity::{ACTIVITY_TIMEOUT, ActivityKind, ChatActivity, activity_text};
pub use alert::MessageAlert;
pub use bot::{BotCommandInfo, CallbackAnswer, InlineButton, InlineButtonAction, ReplyMarkup};
pub use chat::{
    BasicGroupFullRecord, BasicGroupMemberRecord, BasicGroupRecord, ChatFolderFilter, ChatKind,
    ChatListEntry, ChatPeerKind, ChatPosition, ChatRecord, ChatState, OrderedChat, PinMoveError,
    SupergroupFullRecord, SupergroupRecord, move_pinned,
};
pub use chat_command::ChatCommand;
pub use cloud_theme::{CloudTheme, CloudThemeDraft, format_rgb_hex, parse_cloud_theme_draft};
pub use contact::{ContactRecord, MessageContact, parse_add_contact_input};
pub use error::ClientError;
pub use extended_profile::{Birthdate, ProfileColorOption, WebAuthorization, parse_birthdate};
pub use ids::{ChatId, MessageId};
pub use inline_query::{
    InlineBotResult, InlineQueryResponse, InlineResultKind, parse_inline_bot_query,
};
pub use message::{
    BlockquoteBlock, ChatSearchFilter, CodeBlock, EntityTarget, ForwardOrigin, GlobalSearchHit,
    LinkPreview, Media, MediaCounts, MediaFile, MediaKind, MessageContentType, MessageEntry,
    Reaction, ReplyReturnStack, SharedMediaFilter, Sound, TextLine, TextSpan, TextStyle,
    format_duration, format_short_timestamp_at, format_short_timestamp_on, format_size,
    format_timestamp_at, format_timestamp_on, one_line, parse_search_tokens, time_in_zone,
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
pub use schedule::{
    SEND_WHEN_ONLINE, ScheduleSpec, ScheduledMessageEntry, StashedMessage, parse_schedule_input,
};
pub use send::{
    ALBUM_SIZE, Destination, ForwardOptions, LinkPreviewOptions, PinOptions, SendAs, TextQuote,
    album_groups, is_photo, send_groups,
};
pub use session::{DeviceKind, SessionEntry, SignInAlert};
pub use sponsored::SponsoredMessage;
pub use sticker::{StickerEntry, StickerSetEntry};
pub use storage::{ChatStorage, StorageUsage};
pub use td_enums::{
    TdChatList, TdMessageReplyTo, TdMessageReplyToMessage, TdMessageReplyToStory, TdMessageSender,
};
pub use topic::{MessageTopicRef, TopicEntry, TopicInfoUpdate, TopicStateUpdate};
pub use transfer::{FileProgress, Transfer, TransferPurpose, TransferState};
pub use ttl::{AccountTtlDays, AutoDeleteTtl, MuteDuration, ReadParticipant};
pub use user::{UserFullRecord, UserKind, UserRecord, UserStatusKind};
pub use username::parse_username;
