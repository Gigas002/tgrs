//! Conversions between `tdlib-rs` types/enums and [`tgrs_core`] domain models.

pub mod activity;
pub mod draft;
pub mod inline_query;
pub mod message;
pub mod moderation;
pub mod notification_settings;
pub mod ordered_chat;
pub mod privacy;
pub mod profile;
pub mod records;
pub mod session;
#[cfg(feature = "sponsored-messages")]
pub mod sponsored;
pub mod sticker;
pub mod storage;
pub mod td_enums;
pub mod topic;

pub use activity::{activity_kind_from_td, topic_id_from_td};
pub use draft::{draft_text, text_draft};
pub use inline_query::inline_bot_result_from_td;
pub use message::{
    apply_message_content, media_file_from_td, message_entry_from_td, reaction_emoji,
    reactions_from_td,
};
pub use moderation::report_step_from_td;
pub use notification_settings::{
    apply_chat_option, apply_scope_option, chat_settings_from_td, scope_settings_from_td,
    scope_to_td,
};
pub use ordered_chat::OrderedChat;
pub use privacy::{privacy_rules_from_td, privacy_rules_to_td, privacy_setting_to_td};
pub use profile::{birthdate_text, user_status_text};
pub use records::{
    basic_group_full_record_from_td, basic_group_record_from_td, chat_position_from_td,
    chat_record_from_td, client_error_from_td, file_progress_from_td, is_chat_muted,
    message_topic_from_td, message_topic_to_td, supergroup_full_record_from_td,
    supergroup_record_from_td, topic_info_from_td, topic_state_from_td, user_full_record_from_td,
    user_record_from_td, user_status_from_td,
};
pub use session::{session_entries_from_td, session_entry_from_td, sign_in_alert_from_td};
#[cfg(feature = "sponsored-messages")]
pub use sponsored::sponsored_message_from_td;
pub use sticker::{sticker_entry_from_td, sticker_set_from_td, sticker_set_info_from_td};
pub use storage::storage_usage_from_td;
pub use td_enums::{
    chat_list_from_td, chat_list_to_td, message_sender_from_td, message_sender_to_td,
    reply_to_message_from_td, reply_to_message_to_input_td, reply_to_story_from_td,
    reply_to_story_to_td,
};
pub use topic::{apply_topic_info, apply_topic_update, topic_entry_from_td};
