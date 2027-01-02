//! Async MTProto transport abstraction for `tgrs-engine`.
//!
//! Decouples `tgrs-engine`'s storage, scheduler, file cache, update applier,
//! and client logic from the wire MTProto driver (`grammers`), enabling full
//! deterministic offline testing via [`crate::transport::fake::FakeTransport`] and clean wiring
//! once the independent `grammers` fork is attached.

use std::fmt;
use std::future::Future;
use std::pin::Pin;

use zeroize::Zeroizing;

use tgrs_core::client::LoginDetails;
#[cfg(feature = "sponsored-messages")]
use tgrs_core::model::SponsoredMessage;
use tgrs_core::model::{
    BasicGroupFullRecord, BasicGroupRecord, BlockedSender, ChatRecord, ChatSearchFilter,
    ClientError, Destination, ForwardOptions, InlineQueryResponse, MediaCounts, MessageEntry,
    MessageTopicRef, NotificationOption, NotificationSettings, NotificationTarget, PinOptions,
    PrivacyRules, PrivacySetting, PrivacySettings, ProfileChange, ReportStep, SendAs, SessionEntry,
    SharedMediaFilter, StickerEntry, StickerSetEntry, SupergroupFullRecord, SupergroupRecord,
    TdChatList, TdMessageSender, TopicEntry, UserFullRecord, UserRecord,
};

use crate::db::UpdateState;
use crate::updates::EngineUpdate;

pub mod fake;
pub mod grammers;

/// Dialogs batch returned by [`MtprotoTransport::get_dialogs`].
pub type DialogsBatch = (Vec<ChatRecord>, Vec<UserRecord>);

/// Boxed `Send` future alias used by [`MtprotoTransport`] methods.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Next step required during interactive Telegram authentication.
///
/// Redacts raw MTProto `auth_key` material in [`fmt::Debug`].
#[derive(Clone, PartialEq, Eq)]
pub enum AuthChallenge {
    /// Login completed and an auth key for `dc_id` is ready to persist.
    Authorized {
        /// The logged-in user record.
        user: UserRecord,
        /// Primary datacenter id.
        dc_id: i32,
        /// Raw MTProto auth key bytes to encrypt with the keychain key (zeroized on drop).
        auth_key: Zeroizing<Vec<u8>>,
    },
    /// Waiting for login method choice (phone number or QR code).
    NeedLogin,
    /// Waiting for the login verification code sent to Telegram / SMS.
    NeedCode,
    /// Waiting for the user's email address to verify login.
    NeedEmailAddress,
    /// Waiting for the code sent to the user's email address.
    NeedEmailCode,
    /// Waiting for the two-step verification (2FA) cloud password.
    NeedPassword,
    /// Waiting for first and last name to finish new-account registration.
    NeedRegistration,
    /// Waiting for another device to scan/confirm the QR login token URL.
    WaitQrConfirmation {
        /// `tg://login?token=...` URL.
        link: String,
    },
}

impl fmt::Debug for AuthChallenge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Authorized {
                user,
                dc_id,
                auth_key,
            } => f
                .debug_struct("Authorized")
                .field("user_id", &user.id)
                .field("dc_id", dc_id)
                .field("auth_key", &format!("<redacted: {} bytes>", auth_key.len()))
                .finish(),
            Self::NeedLogin => f.write_str("NeedLogin"),
            Self::NeedCode => f.write_str("NeedCode"),
            Self::NeedEmailAddress => f.write_str("NeedEmailAddress"),
            Self::NeedEmailCode => f.write_str("NeedEmailCode"),
            Self::NeedPassword => f.write_str("NeedPassword"),
            Self::NeedRegistration => f.write_str("NeedRegistration"),
            Self::WaitQrConfirmation { .. } => {
                f.write_str("WaitQrConfirmation { link: <redacted> }")
            }
        }
    }
}

/// One downloaded chunk of a Telegram file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChunk {
    /// Raw bytes for this chunk.
    pub bytes: Vec<u8>,
    /// Total file size if known (`0` if unknown).
    pub total_size: i64,
    /// True when this chunk reaches end-of-file.
    pub eof: bool,
}

/// Full profile payload fetched for a user, basic group, or supergroup/channel.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LoadedProfile {
    /// Updated user record if peer is a user.
    pub user: Option<UserRecord>,
    /// Full user info if peer is a user.
    pub user_full: Option<(i64, UserFullRecord)>,
    /// Basic group summary if peer is a basic group.
    pub basic_group: Option<BasicGroupRecord>,
    /// Basic group full info if peer is a basic group.
    pub basic_group_full: Option<(i64, BasicGroupFullRecord)>,
    /// Supergroup/channel summary if peer is a supergroup/channel.
    pub supergroup: Option<SupergroupRecord>,
    /// Supergroup/channel full info if peer is a supergroup/channel.
    pub supergroup_full: Option<(i64, SupergroupFullRecord)>,
}

/// Async MTProto wire transport implemented by `grammers` (or [`fake::FakeTransport`]).
pub trait MtprotoTransport: Send + Sync + std::fmt::Debug {
    /// Inspects current authorization status using an optional persisted auth key.
    fn auth_state<'a>(
        &'a self,
        dc_id: i32,
        existing_key: Option<&'a [u8]>,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>>;

    /// Requests a login code for `phone_number`.
    fn request_login_code<'a>(
        &'a self,
        phone_number: &'a str,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>>;

    /// Submits the login verification `code`.
    fn submit_login_code<'a>(
        &'a self,
        code: &'a str,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>>;

    /// Submits an email address for email-based login verification.
    fn submit_email_address<'a>(
        &'a self,
        email: &'a str,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>>;

    /// Submits the verification code sent to the user's email address.
    fn submit_email_code<'a>(
        &'a self,
        code: &'a str,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>>;

    /// Submits the 2FA cloud password.
    fn submit_password<'a>(
        &'a self,
        password: &'a str,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>>;

    /// Finishes new account registration.
    fn submit_registration<'a>(
        &'a self,
        first_name: &'a str,
        last_name: &'a str,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>>;

    /// Starts QR code login and returns `WaitQrConfirmation`.
    fn request_qr_login(&self) -> BoxFuture<'_, Result<AuthChallenge, ClientError>>;

    /// Polls QR code login status until confirmed, refreshed, or 2FA needed.
    fn poll_qr_login(&self) -> BoxFuture<'_, Result<AuthChallenge, ClientError>>;

    /// Asks for the login code again, sent the next way Telegram has.
    fn resend_login_code(&self) -> BoxFuture<'_, Result<AuthChallenge, ClientError>> {
        Box::pin(async { Err(ClientError::new(501, "RESEND_CODE_UNSUPPORTED")) })
    }

    /// What is known of the code that was sent, and of the password that is asked for.
    fn login_details(&self) -> LoginDetails {
        LoginDetails::default()
    }

    /// The country the user seems to be in, as two capital letters.
    fn login_country(&self) -> BoxFuture<'_, Option<String>> {
        Box::pin(async { None })
    }

    /// Signs out on Telegram's servers.
    fn log_out(&self) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Fetches the current user.
    fn get_me(&self) -> BoxFuture<'_, Result<UserRecord, ClientError>>;

    /// Fetches dialogs (chats + referenced users) for `chat_list`.
    fn get_dialogs(
        &self,
        chat_list: TdChatList,
        limit: i32,
    ) -> BoxFuture<'_, Result<DialogsBatch, ClientError>>;

    /// Drains any [`BasicGroupRecord`] / [`SupergroupRecord`] summaries discovered during
    /// dialog loading so `Store` knows `is_forum`, `member_count`, and usernames upfront.
    fn drain_discovered_groups(&self) -> (Vec<BasicGroupRecord>, Vec<SupergroupRecord>) {
        (Vec::new(), Vec::new())
    }

    /// Fetches message history for a chat or forum topic.
    fn get_history(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        from_message_id: i64,
        offset: i32,
        limit: i32,
    ) -> BoxFuture<'_, Result<Vec<MessageEntry>, ClientError>>;

    /// Fetches missed updates since `state` (`updates.getDifference`).
    fn get_difference(
        &self,
        state: UpdateState,
    ) -> BoxFuture<'_, Result<(UpdateState, Vec<EngineUpdate>), ClientError>>;

    /// Waits for Telegram's next updates: those missed since the last run first, then live ones.
    /// They are in order and complete, so they carry no `pts`.
    fn next_updates(&self) -> BoxFuture<'_, Result<Vec<EngineUpdate>, ClientError>>;

    /// Saves that everything `next_updates` returned is applied: the next run continues after it.
    fn confirm_updates(&self) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Marks messages up to `max_message_id` as read.
    fn mark_read(
        &self,
        chat_id: i64,
        max_message_id: i64,
    ) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Reports online or offline status (`account.updateStatus`).
    fn set_online(&self, online: bool) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Sends a typing action (`messages.setTyping`).
    fn send_typing(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
    ) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Sends a text message.
    fn send_message(
        &self,
        to: Destination,
        text: String,
    ) -> BoxFuture<'_, Result<MessageEntry, ClientError>>;

    /// Uploads and sends one or more local files.
    fn send_files(
        &self,
        to: Destination,
        file_paths: Vec<String>,
        caption: String,
        send_as: SendAs,
    ) -> BoxFuture<'_, Result<Vec<MessageEntry>, ClientError>>;

    /// Sends a sticker.
    fn send_sticker(
        &self,
        to: Destination,
        sticker: StickerEntry,
    ) -> BoxFuture<'_, Result<MessageEntry, ClientError>>;

    /// Edits an existing message's text/caption.
    fn edit_message(
        &self,
        chat_id: i64,
        message_id: i64,
        text: String,
    ) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Replaces the media attachment (and optional caption) of an existing sent message.
    fn edit_message_media(
        &self,
        chat_id: i64,
        message_id: i64,
        path: String,
        send_as: SendAs,
        caption: String,
    ) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Deletes messages in `chat_id`.
    fn delete_messages(
        &self,
        chat_id: i64,
        message_ids: Vec<i64>,
        revoke: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Forwards messages to another chat. Returns how many requested messages could not be
    /// forwarded (`0` when every message succeeded), matching TDLib's contract.
    fn forward_messages(
        &self,
        chat_id: i64,
        from_chat_id: i64,
        message_ids: Vec<i64>,
        options: ForwardOptions,
    ) -> BoxFuture<'_, Result<usize, ClientError>>;

    /// Pins or unpins a message.
    fn set_pinned(
        &self,
        chat_id: i64,
        message_id: i64,
        pinned: bool,
        options: PinOptions,
    ) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Fetches all pinned messages in `chat_id` (or `topic`).
    fn fetch_pinned(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
    ) -> BoxFuture<'_, Result<Vec<MessageEntry>, ClientError>>;

    /// Lists available emoji reactions for a message.
    fn available_reactions(
        &self,
        chat_id: i64,
        message_id: i64,
    ) -> BoxFuture<'_, Result<Vec<String>, ClientError>>;

    /// Adds or removes a reaction on a message.
    fn set_reaction(
        &self,
        chat_id: i64,
        message_id: i64,
        emoji: String,
        add: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Fetches a message's public HTTPS link.
    fn message_link(
        &self,
        chat_id: i64,
        message_id: i64,
    ) -> BoxFuture<'_, Result<String, ClientError>>;

    /// Saves or clears a chat or topic draft.
    fn set_draft(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        text: String,
    ) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Moves a chat to or from the Archive folder.
    fn set_chat_archived(
        &self,
        chat_id: i64,
        archived: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Pins or unpins a chat in its list.
    fn set_chat_pinned(&self, chat_id: i64, pinned: bool)
    -> BoxFuture<'_, Result<(), ClientError>>;

    /// Reorders pinned chats.
    fn set_pinned_chats(
        &self,
        archived: bool,
        chat_ids: Vec<i64>,
    ) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Marks or unmarks a chat as unread.
    fn set_chat_unread_mark(
        &self,
        chat_id: i64,
        unread: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Leaves a group or channel.
    fn leave_chat(&self, chat_id: i64) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Deletes a chat.
    fn delete_chat(&self, chat_id: i64) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Clears a chat's history.
    fn clear_chat_history(
        &self,
        chat_id: i64,
        for_everyone: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Resolves a public `@username` to its chat record.
    fn search_public_chat<'a>(
        &'a self,
        username: &'a str,
    ) -> BoxFuture<'a, Result<ChatRecord, ClientError>>;

    /// Lists forum topics for `chat_id`.
    fn get_forum_topics(&self, chat_id: i64)
    -> BoxFuture<'_, Result<Vec<TopicEntry>, ClientError>>;

    /// Searches messages within `chat_id` with optional sender and date filters.
    fn search_chat_messages(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
        query: String,
        filter: ChatSearchFilter,
        limit: i32,
    ) -> BoxFuture<'_, Result<Vec<MessageEntry>, ClientError>>;

    /// Searches messages globally.
    fn search_global_messages(
        &self,
        query: String,
        limit: i32,
    ) -> BoxFuture<'_, Result<Vec<(i64, MessageEntry)>, ClientError>>;

    /// Finds the next unread mention in `chat_id`.
    fn next_unread_mention(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
    ) -> BoxFuture<'_, Result<Option<MessageEntry>, ClientError>>;

    /// Finds the next message with an unread reaction in `chat_id`.
    fn next_unread_reaction(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
    ) -> BoxFuture<'_, Result<Option<MessageEntry>, ClientError>>;

    /// Searches shared media in `chat_id`.
    fn search_shared_media(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
        filter: SharedMediaFilter,
        from_message_id: i64,
        limit: i32,
    ) -> BoxFuture<'_, Result<Vec<MessageEntry>, ClientError>>;

    /// Counts the shared media in `chat_id` of each kind.
    fn count_shared_media(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
    ) -> BoxFuture<'_, Result<MediaCounts, ClientError>>;

    /// Queries an inline bot.
    fn query_inline_bot<'a>(
        &'a self,
        chat_id: i64,
        bot_username: &'a str,
        query: &'a str,
        offset: &'a str,
    ) -> BoxFuture<'a, Result<InlineQueryResponse, ClientError>>;

    /// Sends a selected inline bot result.
    fn send_inline_query_result(
        &self,
        to: Destination,
        query_id: i64,
        result_id: String,
    ) -> BoxFuture<'_, Result<MessageEntry, ClientError>>;

    /// Lists installed sticker sets (and recent stickers).
    fn get_sticker_sets(&self) -> BoxFuture<'_, Result<Vec<StickerSetEntry>, ClientError>>;

    /// Fetches one sticker set with all stickers.
    fn get_sticker_set(&self, set_id: i64) -> BoxFuture<'_, Result<StickerSetEntry, ClientError>>;

    /// Mutes or unmutes a chat.
    fn set_chat_muted(&self, chat_id: i64, muted: bool) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Fetches notification settings for all scopes and optionally `chat_id`.
    fn notification_settings(
        &self,
        chat_id: Option<i64>,
    ) -> BoxFuture<'_, Result<NotificationSettings, ClientError>>;

    /// Updates a scope or chat notification option.
    fn set_notification_option(
        &self,
        target: NotificationTarget,
        option: NotificationOption,
        value: Option<bool>,
    ) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Fetches server-side privacy settings.
    fn privacy_settings(&self) -> BoxFuture<'_, Result<PrivacySettings, ClientError>>;

    /// Updates one server-side privacy setting.
    fn set_privacy_rules(
        &self,
        setting: PrivacySetting,
        rules: PrivacyRules,
    ) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Updates read-date visibility.
    fn set_show_read_date(&self, show: bool) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Blocks or unblocks a sender.
    fn set_sender_blocked(
        &self,
        sender: TdMessageSender,
        blocked: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Lists blocked senders.
    fn blocked_senders(&self) -> BoxFuture<'_, Result<Vec<BlockedSender>, ClientError>>;

    /// Advances a report flow on a chat/messages.
    fn report_chat<'a>(
        &'a self,
        chat_id: i64,
        option_id: &'a str,
        message_ids: Vec<i64>,
        text: &'a str,
    ) -> BoxFuture<'a, Result<ReportStep, ClientError>>;

    /// Lists active sessions.
    fn active_sessions(&self) -> BoxFuture<'_, Result<Vec<SessionEntry>, ClientError>>;

    /// Terminates one active session.
    fn terminate_session(&self, session_id: i64) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Terminates all other active sessions.
    fn terminate_other_sessions(&self) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Confirms an unconfirmed login session.
    fn confirm_session(&self, session_id: i64) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Applies a profile edit for the logged-in user.
    fn change_profile(&self, change: ProfileChange) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Fetches full profile info for `chat_id`.
    fn load_profile(&self, chat_id: i64) -> BoxFuture<'_, Result<LoadedProfile, ClientError>>;

    /// Fetches official sponsored messages for a public channel (terms §3.3).
    #[cfg(feature = "sponsored-messages")]
    fn get_sponsored_messages(
        &self,
        chat_id: i64,
    ) -> BoxFuture<'_, Result<Vec<SponsoredMessage>, ClientError>>;

    /// Reports that a sponsored message was viewed.
    #[cfg(feature = "sponsored-messages")]
    fn view_sponsored_message(
        &self,
        chat_id: i64,
        message_id: i64,
    ) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Reports that a sponsored message was clicked.
    #[cfg(feature = "sponsored-messages")]
    fn click_sponsored_message(
        &self,
        chat_id: i64,
        message_id: i64,
        is_media_click: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Mutes `chat_id` for `duration_secs` (`0` = unmute, `>= MUTE_FOREVER` = mute forever).
    #[cfg(feature = "timed-ttl")]
    fn mute_chat_for(
        &self,
        chat_id: i64,
        duration_secs: i32,
    ) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Sets a chat's per-chat auto-delete message timer (`0` disables auto-delete).
    #[cfg(feature = "timed-ttl")]
    fn set_chat_auto_delete_time(
        &self,
        chat_id: i64,
        ttl_secs: i32,
    ) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Gets the global default auto-delete timer for new chats (seconds).
    #[cfg(feature = "timed-ttl")]
    fn get_default_auto_delete_time(&self) -> BoxFuture<'_, Result<i32, ClientError>>;

    /// Sets the global default auto-delete timer for new chats (seconds).
    #[cfg(feature = "timed-ttl")]
    fn set_default_auto_delete_time(&self, ttl_secs: i32)
    -> BoxFuture<'_, Result<(), ClientError>>;

    /// Gets the account self-destruct inactivity period in days.
    #[cfg(feature = "timed-ttl")]
    fn get_account_ttl_days(&self) -> BoxFuture<'_, Result<i32, ClientError>>;

    /// Sets the account self-destruct inactivity period in days.
    #[cfg(feature = "timed-ttl")]
    fn set_account_ttl_days(&self, days: i32) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Lists users who read `message_id` in `chat_id`.
    #[cfg(feature = "timed-ttl")]
    fn get_message_read_participants(
        &self,
        chat_id: i64,
        message_id: i64,
    ) -> BoxFuture<'_, Result<Vec<tgrs_core::model::ReadParticipant>, ClientError>>;

    /// Lists all contacts in the user's Telegram address book.
    #[cfg(feature = "contacts")]
    fn get_contacts(
        &self,
    ) -> BoxFuture<'_, Result<Vec<tgrs_core::model::ContactRecord>, ClientError>>;

    /// Adds or updates a Telegram contact (by `user_id` or phone number).
    #[cfg(feature = "contacts")]
    fn add_contact(
        &self,
        user_id: Option<i64>,
        phone: String,
        first_name: String,
        last_name: String,
    ) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Removes `user_id` from the user's Telegram contacts.
    #[cfg(feature = "contacts")]
    fn delete_contact(&self, user_id: i64) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Sends a shared contact card into `to`.
    #[cfg(feature = "contacts")]
    fn share_contact(
        &self,
        to: Destination,
        contact: tgrs_core::model::MessageContact,
    ) -> BoxFuture<'_, Result<MessageEntry, ClientError>>;

    /// Sends a scheduled text message (at timestamp or when peer is online).
    #[cfg(feature = "scheduled-messages")]
    fn send_scheduled_message(
        &self,
        to: Destination,
        text: String,
        spec: tgrs_core::model::ScheduleSpec,
    ) -> BoxFuture<'_, Result<MessageEntry, ClientError>>;

    /// Lists pending scheduled messages in `chat_id`.
    #[cfg(feature = "scheduled-messages")]
    fn get_scheduled_messages(
        &self,
        chat_id: i64,
    ) -> BoxFuture<'_, Result<Vec<tgrs_core::model::ScheduledMessageEntry>, ClientError>>;

    /// Immediately dispatches scheduled messages `message_ids` in `chat_id`.
    #[cfg(feature = "scheduled-messages")]
    fn send_scheduled_now(
        &self,
        chat_id: i64,
        message_ids: Vec<i64>,
    ) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Deletes pending scheduled messages `message_ids` in `chat_id`.
    #[cfg(feature = "scheduled-messages")]
    fn delete_scheduled_messages(
        &self,
        chat_id: i64,
        message_ids: Vec<i64>,
    ) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Presses a bot inline keyboard callback button and returns the bot's answer.
    #[cfg(feature = "bot-keyboards")]
    fn get_bot_callback_answer(
        &self,
        chat_id: i64,
        message_id: i64,
        data: Vec<u8>,
    ) -> BoxFuture<'_, Result<tgrs_core::model::CallbackAnswer, ClientError>>;

    /// Lists websites logged in via Telegram Login Widget.
    #[cfg(feature = "extended-profile")]
    fn get_web_authorizations(
        &self,
    ) -> BoxFuture<'_, Result<Vec<tgrs_core::model::WebAuthorization>, ClientError>>;

    /// Disconnects one website authorization by `hash`.
    #[cfg(feature = "extended-profile")]
    fn reset_web_authorization(&self, hash: i64) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Disconnects all website authorizations.
    #[cfg(feature = "extended-profile")]
    fn reset_all_web_authorizations(&self) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Updates or clears the logged-in user's birthday.
    #[cfg(feature = "extended-profile")]
    fn update_birthday(
        &self,
        birthday: Option<tgrs_core::model::Birthdate>,
    ) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Links or unlinks a personal channel on the user's profile.
    #[cfg(feature = "extended-profile")]
    fn update_personal_channel(
        &self,
        channel_id: Option<i64>,
    ) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Sets or clears the user's profile accent color id.
    #[cfg(feature = "extended-profile")]
    fn update_profile_color(&self, color_id: Option<i32>)
    -> BoxFuture<'_, Result<(), ClientError>>;

    /// Lists cloud themes installed or available on the account (`account.getThemes`).
    #[cfg(feature = "tdesktop-theme")]
    fn get_cloud_themes(
        &self,
    ) -> BoxFuture<'_, Result<Vec<tgrs_core::model::CloudTheme>, ClientError>>;

    /// Installs a cloud theme on the account (`account.installTheme`).
    #[cfg(feature = "tdesktop-theme")]
    fn install_cloud_theme(
        &self,
        id: i64,
        access_hash: i64,
        is_dark: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Creates a new Telegram Cloud Theme (`account.createTheme`).
    #[cfg(feature = "tdesktop-theme")]
    fn create_cloud_theme(
        &self,
        draft: tgrs_core::model::CloudThemeDraft,
    ) -> BoxFuture<'_, Result<tgrs_core::model::CloudTheme, ClientError>>;

    /// Updates an existing Telegram Cloud Theme (`account.updateTheme`).
    #[cfg(feature = "tdesktop-theme")]
    fn update_cloud_theme(
        &self,
        id: i64,
        access_hash: i64,
        draft: tgrs_core::model::CloudThemeDraft,
    ) -> BoxFuture<'_, Result<tgrs_core::model::CloudTheme, ClientError>>;

    /// Saves or unsaves a cloud theme on the account (`account.saveTheme`).
    #[cfg(feature = "tdesktop-theme")]
    fn save_cloud_theme(
        &self,
        id: i64,
        access_hash: i64,
        unsave: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>>;

    /// Downloads one chunk of `file_id` starting at `offset`.
    fn download_file_chunk(
        &self,
        file_id: i32,
        offset: i64,
        limit: usize,
    ) -> BoxFuture<'_, Result<FileChunk, ClientError>>;

    /// Refreshes an expired Telegram `file_reference` for `file_id`.
    fn refresh_file_reference(&self, file_id: i32) -> BoxFuture<'_, Result<(), ClientError>>;
}

/// Placeholder transport returned until the live `grammers` MTProto driver is wired.
#[derive(Debug, Default)]
pub struct UnwiredTransport;

fn unwired_err() -> ClientError {
    ClientError::unavailable(
        "grammers MTProto wire transport is not linked yet (tgrs-engine core, DB, crypto, scheduler, files, and replay are ready; attach the grammers transport adapter to connect live)",
    )
}

impl MtprotoTransport for UnwiredTransport {
    fn auth_state<'a>(
        &'a self,
        _dc_id: i32,
        _existing_key: Option<&'a [u8]>,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn request_login_code<'a>(
        &'a self,
        _phone_number: &'a str,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn submit_login_code<'a>(
        &'a self,
        _code: &'a str,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn submit_email_address<'a>(
        &'a self,
        _email: &'a str,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn submit_email_code<'a>(
        &'a self,
        _code: &'a str,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn submit_password<'a>(
        &'a self,
        _password: &'a str,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn submit_registration<'a>(
        &'a self,
        _first_name: &'a str,
        _last_name: &'a str,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn request_qr_login(&self) -> BoxFuture<'_, Result<AuthChallenge, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn poll_qr_login(&self) -> BoxFuture<'_, Result<AuthChallenge, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn log_out(&self) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn get_me(&self) -> BoxFuture<'_, Result<UserRecord, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn get_dialogs(
        &self,
        _chat_list: TdChatList,
        _limit: i32,
    ) -> BoxFuture<'_, Result<DialogsBatch, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn get_history(
        &self,
        _chat_id: i64,
        _topic_id: Option<i32>,
        _from_message_id: i64,
        _offset: i32,
        _limit: i32,
    ) -> BoxFuture<'_, Result<Vec<MessageEntry>, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn get_difference(
        &self,
        _state: UpdateState,
    ) -> BoxFuture<'_, Result<(UpdateState, Vec<EngineUpdate>), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn next_updates(&self) -> BoxFuture<'_, Result<Vec<EngineUpdate>, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn confirm_updates(&self) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn mark_read(
        &self,
        _chat_id: i64,
        _max_message_id: i64,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn set_online(&self, _online: bool) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn send_typing(
        &self,
        _chat_id: i64,
        _topic: Option<MessageTopicRef>,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn send_message(
        &self,
        _to: Destination,
        _text: String,
    ) -> BoxFuture<'_, Result<MessageEntry, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn send_files(
        &self,
        _to: Destination,
        _file_paths: Vec<String>,
        _caption: String,
        _send_as: SendAs,
    ) -> BoxFuture<'_, Result<Vec<MessageEntry>, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn send_sticker(
        &self,
        _to: Destination,
        _sticker: StickerEntry,
    ) -> BoxFuture<'_, Result<MessageEntry, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn edit_message(
        &self,
        _chat_id: i64,
        _message_id: i64,
        _text: String,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn edit_message_media(
        &self,
        _chat_id: i64,
        _message_id: i64,
        _path: String,
        _send_as: SendAs,
        _caption: String,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn delete_messages(
        &self,
        _chat_id: i64,
        _message_ids: Vec<i64>,
        _revoke: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn forward_messages(
        &self,
        _chat_id: i64,
        _from_chat_id: i64,
        _message_ids: Vec<i64>,
        _options: ForwardOptions,
    ) -> BoxFuture<'_, Result<usize, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn set_pinned(
        &self,
        _chat_id: i64,
        _message_id: i64,
        _pinned: bool,
        _options: PinOptions,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn fetch_pinned(
        &self,
        _chat_id: i64,
        _topic: Option<MessageTopicRef>,
    ) -> BoxFuture<'_, Result<Vec<MessageEntry>, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn available_reactions(
        &self,
        _chat_id: i64,
        _message_id: i64,
    ) -> BoxFuture<'_, Result<Vec<String>, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn set_reaction(
        &self,
        _chat_id: i64,
        _message_id: i64,
        _emoji: String,
        _add: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn message_link(
        &self,
        _chat_id: i64,
        _message_id: i64,
    ) -> BoxFuture<'_, Result<String, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn set_draft(
        &self,
        _chat_id: i64,
        _topic_id: Option<i32>,
        _text: String,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn set_chat_archived(
        &self,
        _chat_id: i64,
        _archived: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn set_chat_pinned(
        &self,
        _chat_id: i64,
        _pinned: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn set_pinned_chats(
        &self,
        _archived: bool,
        _chat_ids: Vec<i64>,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn set_chat_unread_mark(
        &self,
        _chat_id: i64,
        _unread: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn leave_chat(&self, _chat_id: i64) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn delete_chat(&self, _chat_id: i64) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn clear_chat_history(
        &self,
        _chat_id: i64,
        _for_everyone: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn search_public_chat<'a>(
        &'a self,
        _username: &'a str,
    ) -> BoxFuture<'a, Result<ChatRecord, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn get_forum_topics(
        &self,
        _chat_id: i64,
    ) -> BoxFuture<'_, Result<Vec<TopicEntry>, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn search_chat_messages(
        &self,
        _chat_id: i64,
        _topic: Option<MessageTopicRef>,
        _query: String,
        _filter: ChatSearchFilter,
        _limit: i32,
    ) -> BoxFuture<'_, Result<Vec<MessageEntry>, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn search_global_messages(
        &self,
        _query: String,
        _limit: i32,
    ) -> BoxFuture<'_, Result<Vec<(i64, MessageEntry)>, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn next_unread_mention(
        &self,
        _chat_id: i64,
        _topic: Option<MessageTopicRef>,
    ) -> BoxFuture<'_, Result<Option<MessageEntry>, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn next_unread_reaction(
        &self,
        _chat_id: i64,
        _topic: Option<MessageTopicRef>,
    ) -> BoxFuture<'_, Result<Option<MessageEntry>, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn search_shared_media(
        &self,
        _chat_id: i64,
        _topic: Option<MessageTopicRef>,
        _filter: SharedMediaFilter,
        _from_message_id: i64,
        _limit: i32,
    ) -> BoxFuture<'_, Result<Vec<MessageEntry>, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn count_shared_media(
        &self,
        _chat_id: i64,
        _topic: Option<MessageTopicRef>,
    ) -> BoxFuture<'_, Result<MediaCounts, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn query_inline_bot<'a>(
        &'a self,
        _chat_id: i64,
        _bot_username: &'a str,
        _query: &'a str,
        _offset: &'a str,
    ) -> BoxFuture<'a, Result<InlineQueryResponse, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn send_inline_query_result(
        &self,
        _to: Destination,
        _query_id: i64,
        _result_id: String,
    ) -> BoxFuture<'_, Result<MessageEntry, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn get_sticker_sets(&self) -> BoxFuture<'_, Result<Vec<StickerSetEntry>, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn get_sticker_set(&self, _set_id: i64) -> BoxFuture<'_, Result<StickerSetEntry, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn set_chat_muted(
        &self,
        _chat_id: i64,
        _muted: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn notification_settings(
        &self,
        _chat_id: Option<i64>,
    ) -> BoxFuture<'_, Result<NotificationSettings, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn set_notification_option(
        &self,
        _target: NotificationTarget,
        _option: NotificationOption,
        _value: Option<bool>,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn privacy_settings(&self) -> BoxFuture<'_, Result<PrivacySettings, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn set_privacy_rules(
        &self,
        _setting: PrivacySetting,
        _rules: PrivacyRules,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn set_show_read_date(&self, _show: bool) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn set_sender_blocked(
        &self,
        _sender: TdMessageSender,
        _blocked: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn blocked_senders(&self) -> BoxFuture<'_, Result<Vec<BlockedSender>, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn report_chat<'a>(
        &'a self,
        _chat_id: i64,
        _option_id: &'a str,
        _message_ids: Vec<i64>,
        _text: &'a str,
    ) -> BoxFuture<'a, Result<ReportStep, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn active_sessions(&self) -> BoxFuture<'_, Result<Vec<SessionEntry>, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn terminate_session(&self, _session_id: i64) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn terminate_other_sessions(&self) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn confirm_session(&self, _session_id: i64) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn change_profile(&self, _change: ProfileChange) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn load_profile(&self, _chat_id: i64) -> BoxFuture<'_, Result<LoadedProfile, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "sponsored-messages")]
    fn get_sponsored_messages(
        &self,
        _chat_id: i64,
    ) -> BoxFuture<'_, Result<Vec<SponsoredMessage>, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "sponsored-messages")]
    fn view_sponsored_message(
        &self,
        _chat_id: i64,
        _message_id: i64,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "sponsored-messages")]
    fn click_sponsored_message(
        &self,
        _chat_id: i64,
        _message_id: i64,
        _is_media_click: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "timed-ttl")]
    fn mute_chat_for(
        &self,
        _chat_id: i64,
        _duration_secs: i32,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "timed-ttl")]
    fn set_chat_auto_delete_time(
        &self,
        _chat_id: i64,
        _ttl_secs: i32,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "timed-ttl")]
    fn get_default_auto_delete_time(&self) -> BoxFuture<'_, Result<i32, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "timed-ttl")]
    fn set_default_auto_delete_time(
        &self,
        _ttl_secs: i32,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "timed-ttl")]
    fn get_account_ttl_days(&self) -> BoxFuture<'_, Result<i32, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "timed-ttl")]
    fn set_account_ttl_days(&self, _days: i32) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "timed-ttl")]
    fn get_message_read_participants(
        &self,
        _chat_id: i64,
        _message_id: i64,
    ) -> BoxFuture<'_, Result<Vec<tgrs_core::model::ReadParticipant>, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "contacts")]
    fn get_contacts(
        &self,
    ) -> BoxFuture<'_, Result<Vec<tgrs_core::model::ContactRecord>, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "contacts")]
    fn add_contact(
        &self,
        _user_id: Option<i64>,
        _phone: String,
        _first_name: String,
        _last_name: String,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "contacts")]
    fn delete_contact(&self, _user_id: i64) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "contacts")]
    fn share_contact(
        &self,
        _to: Destination,
        _contact: tgrs_core::model::MessageContact,
    ) -> BoxFuture<'_, Result<MessageEntry, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "scheduled-messages")]
    fn send_scheduled_message(
        &self,
        _to: Destination,
        _text: String,
        _spec: tgrs_core::model::ScheduleSpec,
    ) -> BoxFuture<'_, Result<MessageEntry, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "scheduled-messages")]
    fn get_scheduled_messages(
        &self,
        _chat_id: i64,
    ) -> BoxFuture<'_, Result<Vec<tgrs_core::model::ScheduledMessageEntry>, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "scheduled-messages")]
    fn send_scheduled_now(
        &self,
        _chat_id: i64,
        _message_ids: Vec<i64>,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "scheduled-messages")]
    fn delete_scheduled_messages(
        &self,
        _chat_id: i64,
        _message_ids: Vec<i64>,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "bot-keyboards")]
    fn get_bot_callback_answer(
        &self,
        _chat_id: i64,
        _message_id: i64,
        _data: Vec<u8>,
    ) -> BoxFuture<'_, Result<tgrs_core::model::CallbackAnswer, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "extended-profile")]
    fn get_web_authorizations(
        &self,
    ) -> BoxFuture<'_, Result<Vec<tgrs_core::model::WebAuthorization>, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "extended-profile")]
    fn reset_web_authorization(&self, _hash: i64) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "extended-profile")]
    fn reset_all_web_authorizations(&self) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "extended-profile")]
    fn update_birthday(
        &self,
        _birthday: Option<tgrs_core::model::Birthdate>,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "extended-profile")]
    fn update_personal_channel(
        &self,
        _channel_id: Option<i64>,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "extended-profile")]
    fn update_profile_color(
        &self,
        _color_id: Option<i32>,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "tdesktop-theme")]
    fn get_cloud_themes(
        &self,
    ) -> BoxFuture<'_, Result<Vec<tgrs_core::model::CloudTheme>, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "tdesktop-theme")]
    fn install_cloud_theme(
        &self,
        _id: i64,
        _access_hash: i64,
        _is_dark: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "tdesktop-theme")]
    fn create_cloud_theme(
        &self,
        _draft: tgrs_core::model::CloudThemeDraft,
    ) -> BoxFuture<'_, Result<tgrs_core::model::CloudTheme, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "tdesktop-theme")]
    fn update_cloud_theme(
        &self,
        _id: i64,
        _access_hash: i64,
        _draft: tgrs_core::model::CloudThemeDraft,
    ) -> BoxFuture<'_, Result<tgrs_core::model::CloudTheme, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    #[cfg(feature = "tdesktop-theme")]
    fn save_cloud_theme(
        &self,
        _id: i64,
        _access_hash: i64,
        _unsave: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn download_file_chunk(
        &self,
        _file_id: i32,
        _offset: i64,
        _limit: usize,
    ) -> BoxFuture<'_, Result<FileChunk, ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
    fn refresh_file_reference(&self, _file_id: i32) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Err(unwired_err()) })
    }
}
