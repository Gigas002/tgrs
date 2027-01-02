//! TDLib client: requests, the login flow and the update loop.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tgrs_i18n::t;

use tdlib_rs::enums::{
    self, AuthorizationState, BlockList, ChatList, ChatMessageCounts, ForumTopics,
    FoundChatMessages, InputMessageContent, InputMessageReplyTo, LogStream, MessageSource,
    MessageTopic, Messages, OptionValue, ReactionType, SearchMessagesFilter, StickerSets,
    StickerType, User,
};
use tdlib_rs::functions;
use tdlib_rs::types::{
    FormattedText, InputFileId, InputFileLocal, InputMessageDocument, InputMessagePhoto,
    InputMessageSticker, InputMessageText, InputSticker, LogStreamFile, MessageTopicForum,
    OptionValueBoolean, OptionValueInteger, ReactionTypeEmoji,
};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use tokio::task::JoinHandle;

use crate::convert::{
    apply_chat_option, apply_scope_option, basic_group_full_record_from_td, chat_list_to_td,
    chat_record_from_td, chat_settings_from_td, client_error_from_td, inline_bot_result_from_td,
    message_entry_from_td, message_sender_from_td, message_sender_to_td, message_topic_to_td,
    privacy_rules_from_td, privacy_rules_to_td, privacy_setting_to_td,
    reply_to_message_to_input_td, report_step_from_td, scope_settings_from_td, scope_to_td,
    session_entries_from_td, sticker_entry_from_td, sticker_set_from_td, sticker_set_info_from_td,
    storage_usage_from_td, supergroup_full_record_from_td, text_draft, topic_entry_from_td,
    user_full_record_from_td, user_record_from_td,
};
use crate::store::Store;
use tgrs_core::client::{BackendCapabilities, BackendKind};
use tgrs_core::model::notification_settings::MUTE_FOREVER;
pub use tgrs_core::model::{
    ALBUM_SIZE, Destination, ForwardOptions, LinkPreviewOptions, PinOptions, SendAs, TextQuote,
    album_groups, is_photo, send_groups,
};
use tgrs_core::model::{
    BlockedSender, ChatSearchFilter, ClientError, InlineQueryResponse, MediaCounts, MessageEntry,
    MessageTopicRef, NotificationOption, NotificationScope, NotificationSettings,
    NotificationTarget, PrivacyRules, PrivacySetting, PrivacySettings, ProfileChange,
    ProfileSource, ReportStep, SessionEntry, SharedMediaFilter, StickerEntry, StickerSetEntry,
    StorageUsage, TdChatList, TdMessageReplyToMessage, TdMessageSender, TopicEntry,
};

/// The chats with the most files that the storage popup lists.
const STORAGE_CHAT_LIMIT: i32 = 10;

mod auth;
mod logging;
mod updates;

#[cfg(test)]
mod tests;

pub use auth::{
    Authenticator, CodeSent, Detour, Login, LoginDetails, Proxy, ProxyKind, TdLogging, TdParams,
    Unattended,
};
pub use logging::configure_logging;
pub use updates::Notification;

/// Backend-neutral error type returned by TDLib requests.
pub type TdError = ClientError;

/// Capabilities reported by the TDLib backend.
pub fn tdlib_capabilities() -> BackendCapabilities {
    BackendCapabilities {
        backend: BackendKind::Tdlib,
        // `use_secret_chats` is false in `set_tdlib_parameters` and no secret-chat RPCs exist.
        secret_chats: false,
        sponsored_messages: cfg!(feature = "sponsored-messages"),
        tdlib_logging: true,
        qr_login: true,
        email_login: true,
        two_factor: true,
        storage_stats: true,
        proxy_socks5: true,
        proxy_http: true,
        proxy_mtproto: true,
    }
}

/// Helper mapping TDLib's RPC errors into [`ClientError`].
trait TdResultExt<T> {
    fn client_err(self) -> Result<T, ClientError>;
}

impl<T> TdResultExt<T> for Result<T, tdlib_rs::types::Error> {
    fn client_err(self) -> Result<T, ClientError> {
        self.map_err(client_error_from_td)
    }
}

/// Messages per `getChatHistory` request.
const HISTORY_BATCH: i32 = 50;
/// Topics per `getForumTopics` request (TDLib's maximum).
const TOPICS_BATCH: i32 = 100;
/// Blocked users and chats per `getBlockedMessageSenders` request (TDLib's maximum).
const BLOCKED_BATCH: i32 = 100;
/// Topics loaded for a forum at most.
const MAX_TOPICS: usize = 1000;
/// Chats with notifications shown at once; any positive value enables them.
const NOTIFICATION_GROUP_COUNT_MAX: i64 = 25;

/// The requests that only need the client id and the store. Cheap to
/// clone into background tasks, so slow requests don't hold up the caller.
#[derive(Debug, Clone)]
pub struct Requests {
    client_id: i32,
    store: Arc<Store>,
}

/// A TDLib client: logs in, receives updates into the store and sends requests.
pub struct Client {
    requests: Requests,
    params: TdParams,
    auth_rx: UnboundedReceiver<AuthorizationState>,
    auth_tx: Option<UnboundedSender<AuthorizationState>>,
    have_authorization: bool,
    /// Whether the database was opened with [`TdParams::database_encryption_key`].
    database_encrypted: bool,
    can_quit: Arc<AtomicBool>,
    /// Chat lists TDLib has loaded every chat of.
    updates: Option<JoinHandle<()>>,
}

impl Client {
    /// Creates a TDLib client. Call [`Client::start`] before [`Client::authorize`].
    pub fn new(store: Arc<Store>, params: TdParams) -> Self {
        let (auth_tx, auth_rx) = tokio::sync::mpsc::unbounded_channel();
        let client_id = tdlib_rs::create_client();
        tracing::info!("Created TDLib client with client_id: {}", client_id);

        Self {
            requests: Requests { client_id, store },
            params,
            auth_rx,
            auth_tx: Some(auth_tx),
            have_authorization: false,
            database_encrypted: false,
            can_quit: Arc::new(AtomicBool::new(false)),
            updates: None,
        }
    }

    /// The store the updates go to.
    pub fn store(&self) -> &Arc<Store> {
        &self.store
    }

    /// The requests that can run in a background task.
    pub fn requests(&self) -> Requests {
        self.requests.clone()
    }

    /// Capabilities of the TDLib backend.
    pub fn capabilities(&self) -> BackendCapabilities {
        tdlib_capabilities()
    }

    /// TDLib's id for this client.
    pub fn client_id(&self) -> i32 {
        self.client_id
    }

    /// Whether the user is logged in.
    pub fn is_authorized(&self) -> bool {
        self.have_authorization
    }

    /// Whether the TDLib database is encrypted. False when no key was given,
    /// or when the given key didn't match and the database was opened unencrypted.
    pub fn is_database_encrypted(&self) -> bool {
        self.database_encrypted
    }

    /// Starts the TDLib update loop; changes are announced on `notify`.
    pub fn start(&mut self, notify: UnboundedSender<Notification>) {
        if let Some(auth_tx) = self.auth_tx.take() {
            self.updates = Some(tokio::spawn(updates::run(
                Arc::clone(&self.store),
                auth_tx,
                Arc::clone(&self.can_quit),
                notify,
            )));
        }
    }

    /// Waits for the update loop to finish after the client was closed.
    ///
    /// If TDLib has not yet reached `AuthorizationState::Closed`, closes it
    /// and drains remaining authorization updates first so TDLib's background
    /// threads stop cleanly before process exit.
    pub async fn join(&mut self) {
        // Drop any unstarted sender so `auth_rx.recv()` can never hang forever.
        self.auth_tx = None;
        if !self.can_quit.load(Ordering::Acquire) && self.updates.is_some() {
            self.close().await;
            while let Some(state) = self.auth_rx.recv().await {
                if matches!(state, AuthorizationState::Closed) {
                    self.can_quit.store(true, Ordering::Release);
                    break;
                }
            }
        }
        if let Some(handle) = self.updates.take()
            && let Err(e) = handle.await
        {
            tracing::error!("TDLib update loop failed: {e}");
        }
    }

    /// Applies `logging` to this client. Also the first request, which tdlib_rs
    /// needs to start receiving updates; call [`configure_logging`] before
    /// creating the client so TDLib's start-up isn't logged to the terminal.
    pub async fn set_logging(&self, logging: &TdLogging) {
        // tdlib_rs needs one request with the client to start receiving updates for it.
        if let Err(e) =
            functions::set_log_verbosity_level(logging.verbosity_level, self.client_id).await
        {
            tracing::error!("Failed to set TDLib log verbosity: {e:?}");
        }

        let log_stream_file = LogStreamFile {
            path: logging.path.to_string_lossy().into_owned(),
            max_file_size: 1 << 27,
            redirect_stderr: logging.redirect_stderr,
        };
        if let Err(e) =
            functions::set_log_stream(LogStream::File(log_stream_file), self.client_id).await
        {
            tracing::error!("Failed to set TDLib log stream: {e:?}");
        }
    }

    /// Drives the authorization state machine until the client is ready or closed.
    pub async fn authorize(&mut self, auth: &mut impl Authenticator) {
        tracing::info!("Handling authorization state");
        // The step to ask again, after a rejected answer
        let mut again = None;
        while let Some(state) = match again.take() {
            Some(state) => Some(state),
            None => self.auth_rx.recv().await,
        } {
            if asks(&state) {
                if !auth.can_answer() {
                    tracing::info!("Nobody to sign in: closing");
                    self.close().await;
                } else {
                    match self.answer(&state, auth).await {
                        Ok(()) if !auth.can_answer() => {
                            tracing::info!("Sign-in stopped while answering: closing");
                            self.close().await;
                        }
                        Ok(()) => {}
                        Err(e) => {
                            auth.report_error(&e.message);
                            again = Some(state);
                        }
                    }
                }
                continue;
            }
            match state {
                AuthorizationState::WaitTdlibParameters => {
                    let key = self.params.database_encryption_key.clone();
                    let mut response = self.set_tdlib_parameters(key.clone()).await;
                    // The key doesn't match an existing unencrypted database
                    // (e.g. a previous re-encryption failed): open it without
                    // one, so the caller can encrypt it again.
                    if let Err(e) = &response
                        && !key.is_empty()
                    {
                        tracing::warn!("Opening the TDLib database with its key failed: {e:?}");
                        response = self.set_tdlib_parameters(String::new()).await;
                        self.database_encrypted = false;
                    } else {
                        self.database_encrypted = !key.is_empty();
                    }
                    if let Err(e) = response {
                        auth.report_error(&e.message);
                        // Nothing more can happen without parameters
                        self.close().await;
                        continue;
                    }
                    // Before TDLib establishes connections
                    if let Some(proxy) = &self.params.proxy {
                        self.add_proxy(proxy).await;
                    }
                }
                AuthorizationState::WaitOtherDeviceConfirmation(x) => auth.confirm_link(&x.link),
                AuthorizationState::Ready => {
                    self.have_authorization = true;
                    break;
                }
                AuthorizationState::LoggingOut => {
                    self.have_authorization = false;
                    tracing::info!("Logging out");
                }
                AuthorizationState::Closing => {
                    self.have_authorization = false;
                    tracing::info!("Closing");
                }
                AuthorizationState::Closed => {
                    tracing::info!("Closed");
                    self.can_quit.store(true, Ordering::Release);
                    break;
                }
                AuthorizationState::WaitPremiumPurchase(_) => {
                    tracing::info!("Waiting for premium purchase confirmation");
                }
                // Answered above
                _ => {}
            }
        }
    }

    /// Asks `auth` for what `state` waits for and sends it.
    async fn answer(
        &self,
        state: &AuthorizationState,
        auth: &mut impl Authenticator,
    ) -> Result<(), TdError> {
        /// What was typed.
        enum Typed {
            Login(Login),
            Text(String),
            Names(String, String),
        }
        let id = self.client_id;
        auth.told(auth::login_details(state));
        let typed = match state {
            AuthorizationState::WaitPhoneNumber => Typed::Login(auth.login()),
            AuthorizationState::WaitEmailAddress(_) => Typed::Text(auth.email_address()),
            AuthorizationState::WaitEmailCode(_) => Typed::Text(auth.email_code()),
            AuthorizationState::WaitCode(_) => Typed::Text(auth.code()),
            AuthorizationState::WaitRegistration(_) => {
                let (first_name, last_name) = auth.registration();
                Typed::Names(first_name, last_name)
            }
            AuthorizationState::WaitPassword(_) => Typed::Text(auth.password()),
            _ => return Ok(()),
        };
        if !auth.can_answer() {
            return Ok(());
        }
        let typed = match auth.detour() {
            Some(Detour::Login(login)) => Typed::Login(login),
            Some(Detour::ResendCode) => {
                return functions::resend_authentication_code(None, id)
                    .await
                    .client_err();
            }
            None => typed,
        };
        match (typed, state) {
            (Typed::Login(Login::PhoneNumber(phone_number)), _) => {
                functions::set_authentication_phone_number(phone_number, None, id)
                    .await
                    .client_err()
            }
            (Typed::Login(Login::QrCode), _) => {
                functions::request_qr_code_authentication(Vec::new(), id)
                    .await
                    .client_err()
            }
            (Typed::Names(first_name, last_name), _) => {
                functions::register_user(first_name, last_name, false, id)
                    .await
                    .client_err()
            }
            (Typed::Text(email), AuthorizationState::WaitEmailAddress(_)) => {
                functions::set_authentication_email_address(email, id)
                    .await
                    .client_err()
            }
            (Typed::Text(code), AuthorizationState::WaitEmailCode(_)) => {
                functions::check_authentication_email_code(
                    enums::EmailAddressAuthentication::Code(
                        tdlib_rs::types::EmailAddressAuthenticationCode { code },
                    ),
                    id,
                )
                .await
                .client_err()
            }
            (Typed::Text(password), AuthorizationState::WaitPassword(_)) => {
                functions::check_authentication_password(password, id)
                    .await
                    .client_err()
            }
            (Typed::Text(code), _) => functions::check_authentication_code(code, id)
                .await
                .client_err(),
        }
    }

    async fn set_tdlib_parameters(&self, database_encryption_key: String) -> Result<(), TdError> {
        let params = &self.params;
        functions::set_tdlib_parameters(
            params.use_test_dc,
            params.database_dir.to_string_lossy().into_owned(),
            String::new(),
            database_encryption_key,
            params.use_file_database,
            params.use_chat_info_database,
            params.use_message_database,
            false,
            params.api_id,
            params.api_hash.clone(),
            params.system_language_code.clone(),
            params.device_model.clone(),
            params.system_version.clone(),
            params.application_version.clone(),
            self.client_id,
        )
        .await
        .client_err()
    }

    /// Re-encrypts the TDLib database with `key` (base64; empty decrypts it).
    pub async fn set_database_encryption_key(&mut self, key: String) -> Result<(), TdError> {
        let encrypted = !key.is_empty();
        functions::set_database_encryption_key(key, self.client_id)
            .await
            .client_err()?;
        self.database_encrypted = encrypted;
        Ok(())
    }

    async fn add_proxy(&self, proxy: &Proxy) {
        tracing::info!(
            "Setting up {:?} proxy: {}:{}",
            proxy.kind,
            proxy.server,
            proxy.port
        );
        match functions::add_proxy(auth::td_proxy(proxy), true, String::new(), self.client_id).await
        {
            Ok(enums::AddedProxy::AddedProxy(added)) => {
                tracing::info!("Proxy added and enabled: id={}", added.id);
            }
            Err(e) => {
                tracing::error!("Failed to add proxy: {} (code: {})", e.message, e.code);
            }
        }
    }

    /// Closes the TDLib instance; [`Client::authorize`] then observes `Closed`.
    pub async fn close(&mut self) {
        self.have_authorization = false;
        if self.can_quit.load(Ordering::Acquire) {
            return;
        }
        match functions::close(self.client_id).await {
            Ok(()) => tracing::info!("TDLib client closed"),
            Err(e) => tracing::error!("Error closing TDLib client: {e:?}"),
        }
    }

    /// Logs out of Telegram.
    pub async fn log_out(&mut self) {
        match functions::log_out(self.client_id).await {
            Ok(()) => tracing::info!("Logged out"),
            Err(e) => tracing::error!("Error logging out: {e:?}"),
        }
    }

    /// Asks for the logged-in user; the answer goes to the store.
    pub async fn get_me(&self) {
        match functions::get_me(self.client_id).await {
            Ok(User::User(me)) => self.store.set_me(me.id),
            Err(e) => tracing::error!("Failed to get me: {e:?}"),
        }
    }
}

impl std::ops::Deref for Client {
    type Target = Requests;

    fn deref(&self) -> &Requests {
        &self.requests
    }
}

impl Requests {
    /// Capabilities of the TDLib backend.
    pub fn capabilities(&self) -> BackendCapabilities {
        tdlib_capabilities()
    }

    /// A handle for downloading files that can be moved into other tasks.
    pub fn files(&self) -> Files {
        Files {
            client_id: self.client_id,
        }
    }

    /// Loads up to `limit` more chats of `chat_list`; false once every chat is loaded.
    pub async fn load_chats(&self, chat_list: TdChatList, limit: i32) -> bool {
        // TDLib answers with a 404 once every chat is loaded
        let list = Some(chat_list_to_td(chat_list));
        functions::load_chats(list, limit, self.client_id)
            .await
            .inspect_err(|e| tracing::info!("stopped loading chats of {chat_list:?}: {e:?}"))
            .is_ok()
    }

    /// Chat IDs whose title matches `query`.
    pub async fn search_chats(&self, query: &str) -> Result<Vec<i64>, TdError> {
        match functions::search_chats(query.to_owned(), None, 50, self.client_id).await {
            Ok(enums::Chats::Chats(chats)) => Ok(chats.chat_ids),
            Err(e) => {
                tracing::error!("Failed to search chats for {query:?}: {e:?}");
                Err(client_error_from_td(e))
            }
        }
    }

    /// Marks the open chat's unread messages as read.
    pub async fn view_all_messages(&self) {
        let message_ids = self.store.unread_messages();
        if message_ids.is_empty() {
            return;
        }
        let source = if self.store.open_topic_id().is_some() {
            Some(MessageSource::ForumTopicHistory)
        } else {
            Some(MessageSource::ChatHistory)
        };
        if let Err(e) = functions::view_messages(
            self.store.open_chat_id().as_i64(),
            message_ids,
            source,
            true,
            self.client_id,
        )
        .await
        {
            tracing::error!("Failed to view all messages: {e:?}");
        }
    }

    async fn td_chat_notification_settings(
        &self,
        chat_id: i64,
    ) -> Option<tdlib_rs::types::ChatNotificationSettings> {
        match functions::get_chat(chat_id, self.client_id).await {
            Ok(enums::Chat::Chat(chat)) => Some(chat.notification_settings),
            Err(_) => None,
        }
    }

    /// Turns a chat's notifications off for good, or back on. Its other
    /// notification settings are kept.
    pub async fn set_chat_muted(&self, chat_id: i64, muted: bool) -> Result<(), TdError> {
        let Some(mut settings) = self.td_chat_notification_settings(chat_id).await else {
            return Ok(());
        };
        settings.use_default_mute_for = false;
        settings.mute_for = if muted { MUTE_FOREVER } else { 0 };
        functions::set_chat_notification_settings(chat_id, settings, self.client_id)
            .await
            .inspect_err(|e| tracing::error!("Failed to mute chat {chat_id}: {e:?}"))
            .client_err()
    }

    /// The defaults of private chats, groups and channels, and `chat_id`'s
    /// own settings when given.
    pub async fn notification_settings(
        &self,
        chat_id: Option<i64>,
    ) -> Result<NotificationSettings, TdError> {
        let mut scopes = Vec::with_capacity(NotificationScope::ALL.len());
        for scope in NotificationScope::ALL {
            let enums::ScopeNotificationSettings::ScopeNotificationSettings(td) =
                functions::get_scope_notification_settings(scope_to_td(scope), self.client_id)
                    .await
                    .inspect_err(|e| {
                        tracing::error!("Failed to get notification settings of {scope:?}: {e:?}")
                    })
                    .client_err()?;
            scopes.push(scope_settings_from_td(scope, &td));
        }
        let chat = if let Some(chat_id) = chat_id.filter(|id| *id != 0) {
            if let (Some(state), Some(td)) = (
                self.store.chat_state(chat_id),
                self.td_chat_notification_settings(chat_id).await,
            ) {
                Some(chat_settings_from_td(chat_id, state.title, state.kind, &td))
            } else {
                None
            }
        } else {
            None
        };
        Ok(NotificationSettings { scopes, chat })
    }

    /// Turns a notification option on or off for a scope, or for a chat,
    /// where None goes back to the scope's default. The other settings are kept.
    pub async fn set_notification_option(
        &self,
        target: NotificationTarget,
        option: NotificationOption,
        value: Option<bool>,
    ) -> Result<(), TdError> {
        match target {
            NotificationTarget::Scope(scope) => {
                let enums::ScopeNotificationSettings::ScopeNotificationSettings(mut td) =
                    functions::get_scope_notification_settings(scope_to_td(scope), self.client_id)
                        .await
                        .client_err()?;
                apply_scope_option(&mut td, option, value.unwrap_or(true));
                functions::set_scope_notification_settings(scope_to_td(scope), td, self.client_id)
                    .await
                    .inspect_err(|e| {
                        tracing::error!("Failed to set notification settings of {scope:?}: {e:?}")
                    })
                    .client_err()
            }
            NotificationTarget::Chat(chat_id) => {
                let Some(mut td) = self.td_chat_notification_settings(chat_id).await else {
                    return Ok(());
                };
                apply_chat_option(&mut td, option, value);
                functions::set_chat_notification_settings(chat_id, td, self.client_id)
                    .await
                    .inspect_err(|e| {
                        tracing::error!("Failed to set notification settings of {chat_id}: {e:?}")
                    })
                    .client_err()
            }
        }
    }

    /// Who sees what of yours, with the read time setting.
    pub async fn privacy_settings(&self) -> Result<PrivacySettings, TdError> {
        let mut rules = Vec::with_capacity(PrivacySetting::ALL.len());
        for setting in PrivacySetting::ALL {
            let enums::UserPrivacySettingRules::UserPrivacySettingRules(td) =
                functions::get_user_privacy_setting_rules(
                    privacy_setting_to_td(setting),
                    self.client_id,
                )
                .await
                .inspect_err(|e| tracing::error!("Failed to get privacy of {setting:?}: {e:?}"))
                .client_err()?;
            rules.push((setting, privacy_rules_from_td(&td)));
        }
        let enums::ReadDatePrivacySettings::ReadDatePrivacySettings(read_date) =
            functions::get_read_date_privacy_settings(self.client_id)
                .await
                .inspect_err(|e| tracing::error!("Failed to get read date privacy: {e:?}"))
                .client_err()?;
        Ok(PrivacySettings {
            rules,
            show_read_date: read_date.show_read_date,
        })
    }

    /// Saves who sees `setting`.
    pub async fn set_privacy_rules(
        &self,
        setting: PrivacySetting,
        rules: &PrivacyRules,
    ) -> Result<(), TdError> {
        functions::set_user_privacy_setting_rules(
            privacy_setting_to_td(setting),
            privacy_rules_to_td(rules),
            self.client_id,
        )
        .await
        .inspect_err(|e| tracing::error!("Failed to set privacy of {setting:?}: {e:?}"))
        .client_err()
    }

    /// Shows others when you read their messages, or hides it.
    pub async fn set_show_read_date(&self, show: bool) -> Result<(), TdError> {
        functions::set_read_date_privacy_settings(
            tdlib_rs::types::ReadDatePrivacySettings {
                show_read_date: show,
            },
            self.client_id,
        )
        .await
        .inspect_err(|e| tracing::error!("Failed to set read date privacy: {e:?}"))
        .client_err()
    }

    /// Tells the chat, or one of its forum topics, that you're typing;
    /// Telegram shows it for about 5 seconds.
    pub async fn send_typing(&self, chat_id: i64, topic: Option<MessageTopicRef>) {
        if let Err(e) = functions::send_chat_action(
            chat_id,
            topic.map(message_topic_to_td),
            Some(enums::ChatAction::Typing),
            self.client_id,
        )
        .await
        {
            tracing::debug!("Failed to send typing to {chat_id}: {e:?}");
        }
    }

    /// Moves a chat to the archive, or back to the main chat list.
    pub async fn set_chat_archived(&self, chat_id: i64, archived: bool) -> Result<(), TdError> {
        let list = if archived {
            ChatList::Archive
        } else {
            ChatList::Main
        };
        functions::add_chat_to_list(chat_id, list, self.client_id)
            .await
            .inspect_err(|e| tracing::error!("Failed to move chat {chat_id}: {e:?}"))
            .client_err()
    }

    /// Pins a chat at the top of its chat list (the archive for an archived
    /// chat), or unpins it.
    pub async fn set_chat_pinned(&self, chat_id: i64, pinned: bool) -> Result<(), TdError> {
        let list = if self.store.is_archived(chat_id) {
            ChatList::Archive
        } else {
            ChatList::Main
        };
        functions::toggle_chat_is_pinned(list, chat_id, pinned, self.client_id)
            .await
            .inspect_err(|e| tracing::error!("Failed to pin chat {chat_id}: {e:?}"))
            .client_err()
    }

    /// Keeps `text` as the unsent message of a chat, or of one of its forum
    /// topics (none for the General topic); blank text clears it.
    pub async fn set_draft(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        text: &str,
    ) -> Result<(), TdError> {
        let topic = topic_id
            .map(|forum_topic_id| MessageTopic::Forum(MessageTopicForum { forum_topic_id }));
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i32);
        functions::set_chat_draft_message(chat_id, topic, text_draft(text, now), self.client_id)
            .await
            .inspect_err(|e| tracing::error!("Failed to save the draft of {chat_id}: {e:?}"))
            .client_err()
    }

    /// Sets the order of the pinned chats of the main chat list, or of the
    /// archive, top first.
    pub async fn set_pinned_chats(
        &self,
        archived: bool,
        chat_ids: Vec<i64>,
    ) -> Result<(), TdError> {
        let list = if archived {
            ChatList::Archive
        } else {
            ChatList::Main
        };
        functions::set_pinned_chats(list, chat_ids, self.client_id)
            .await
            .inspect_err(|e| tracing::error!("Failed to reorder pinned chats: {e:?}"))
            .client_err()
    }

    /// Reads a chat up to `last_message_id` (0: nothing to read) with its
    /// mentions, or marks it as unread.
    pub async fn set_chat_read(
        &self,
        chat_id: i64,
        read: bool,
        last_message_id: i64,
    ) -> Result<(), TdError> {
        if !read {
            return functions::toggle_chat_is_marked_as_unread(chat_id, true, self.client_id)
                .await
                .inspect_err(|e| tracing::error!("Failed to mark chat {chat_id} unread: {e:?}"))
                .client_err();
        }
        if last_message_id != 0 {
            functions::view_messages(chat_id, vec![last_message_id], None, true, self.client_id)
                .await
                .inspect_err(|e| tracing::error!("Failed to read chat {chat_id}: {e:?}"))
                .client_err()?;
        }
        functions::read_all_chat_mentions(chat_id, self.client_id)
            .await
            .inspect_err(|e| tracing::error!("Failed to read mentions of {chat_id}: {e:?}"))
            .client_err()?;
        functions::toggle_chat_is_marked_as_unread(chat_id, false, self.client_id)
            .await
            .inspect_err(|e| tracing::error!("Failed to mark chat {chat_id} read: {e:?}"))
            .client_err()
    }

    /// Leaves a group or channel.
    pub async fn leave_chat(&self, chat_id: i64) -> Result<(), TdError> {
        functions::leave_chat(chat_id, self.client_id)
            .await
            .inspect_err(|e| tracing::error!("Failed to leave chat {chat_id}: {e:?}"))
            .client_err()
    }

    /// Deletes a chat's history for you and removes it from the chat list.
    pub async fn delete_chat(&self, chat_id: i64) -> Result<(), TdError> {
        functions::delete_chat_history(chat_id, true, false, self.client_id)
            .await
            .inspect_err(|e| tracing::error!("Failed to delete chat {chat_id}: {e:?}"))
            .client_err()
    }

    /// Deletes every message of a chat, keeping it in the chat list: for
    /// you, or for everyone in it.
    pub async fn clear_chat_history(
        &self,
        chat_id: i64,
        for_everyone: bool,
    ) -> Result<(), TdError> {
        functions::delete_chat_history(chat_id, false, for_everyone, self.client_id)
            .await
            .inspect_err(|e| tracing::error!("Failed to clear the history of {chat_id}: {e:?}"))
            .client_err()
    }

    /// The chat of a public username (without `@`): a person's, bot's,
    /// group's or channel's. It's added to the store if TDLib hadn't sent it.
    pub async fn search_public_chat(&self, username: &str) -> Result<i64, TdError> {
        let enums::Chat::Chat(chat) =
            functions::search_public_chat(username.to_owned(), self.client_id)
                .await
                .inspect_err(|e| tracing::warn!("No public chat @{username}: {e:?}"))
                .client_err()?;
        let chat_id = chat.id;
        self.store
            .chats()
            .entry(chat_id)
            .or_insert_with(|| chat_record_from_td(&chat));
        Ok(chat_id)
    }

    /// Puts someone on your block list, or takes them off it.
    pub async fn set_sender_blocked(
        &self,
        sender: TdMessageSender,
        blocked: bool,
    ) -> Result<(), TdError> {
        let block_list = blocked.then_some(BlockList::Main);
        functions::set_message_sender_block_list(
            message_sender_to_td(sender),
            block_list,
            self.client_id,
        )
        .await
        .inspect_err(|e| tracing::error!("Failed to block {sender:?}: {e:?}"))
        .client_err()
    }

    /// Blocks or unblocks the person or bot of a private or secret chat.
    pub async fn set_chat_blocked(&self, chat_id: i64, blocked: bool) -> Result<(), TdError> {
        match self.store.profile_source(chat_id) {
            Some(ProfileSource::User(user_id)) => {
                self.set_sender_blocked(TdMessageSender::User(user_id), blocked)
                    .await
            }
            _ => Ok(()),
        }
    }

    /// Everyone on your block list, newest first, with their names.
    pub async fn blocked_senders(&self) -> Result<Vec<BlockedSender>, TdError> {
        let mut senders = Vec::new();
        loop {
            let enums::MessageSenders::MessageSenders(page) =
                functions::get_blocked_message_senders(
                    BlockList::Main,
                    senders.len() as i32,
                    BLOCKED_BATCH,
                    self.client_id,
                )
                .await
                .inspect_err(|e| tracing::error!("Failed to list blocked senders: {e:?}"))
                .client_err()?;
            let done = page.senders.is_empty();
            senders.extend(page.senders.iter().map(message_sender_from_td));
            if done || senders.len() >= page.total_count as usize {
                break;
            }
        }
        let mut blocked = Vec::with_capacity(senders.len());
        for sender in senders {
            blocked.push(BlockedSender {
                sender,
                name: self.sender_name(sender).await,
            });
        }
        Ok(blocked)
    }

    /// A user's or chat's name, asking TDLib for ones not known yet.
    async fn sender_name(&self, sender: TdMessageSender) -> String {
        match sender {
            TdMessageSender::User(user_id) if !self.store.users().contains_key(&user_id) => {
                if let Ok(User::User(user)) = functions::get_user(user_id, self.client_id).await {
                    self.store
                        .users()
                        .insert(user_id, user_record_from_td(&user));
                }
            }
            TdMessageSender::Chat(chat_id) if !self.store.chats().contains_key(&chat_id) => {
                if let Ok(enums::Chat::Chat(chat)) =
                    functions::get_chat(chat_id, self.client_id).await
                {
                    self.store
                        .chats()
                        .entry(chat_id)
                        .or_insert_with(|| chat_record_from_td(&chat));
                }
            }
            _ => {}
        }
        self.store
            .sender_name(sender)
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| match sender {
                TdMessageSender::User(id) | TdMessageSender::Chat(id) => format!("#{id}"),
            })
    }

    /// Takes a step reporting a chat, or `message_ids` in it: an empty
    /// `option_id` starts, then each answers the step before.
    pub async fn report_chat(
        &self,
        chat_id: i64,
        option_id: &str,
        message_ids: Vec<i64>,
        text: &str,
    ) -> Result<ReportStep, TdError> {
        functions::report_chat(
            chat_id,
            option_id.to_owned(),
            message_ids,
            text.to_owned(),
            self.client_id,
        )
        .await
        .map(report_step_from_td)
        .inspect_err(|e| tracing::error!("Failed to report chat {chat_id}: {e:?}"))
        .client_err()
    }

    /// Forwards messages of `from_chat_id` to `chat_id` (to a forum's
    /// General topic). With `send_copy`, they're sent as new messages
    /// without the original author. Returns how many TDLib couldn't forward.
    pub async fn forward_messages(
        &self,
        chat_id: i64,
        from_chat_id: i64,
        mut message_ids: Vec<i64>,
        options: ForwardOptions,
    ) -> Result<usize, TdError> {
        // TDLib wants them in increasing order
        message_ids.sort_unstable();
        message_ids.dedup();
        let enums::Messages::Messages(sent) = functions::forward_messages(
            chat_id,
            options.topic.map(message_topic_to_td),
            from_chat_id,
            message_ids,
            None,
            options.send_copy,
            options.drop_captions,
            self.client_id,
        )
        .await
        .inspect_err(|e| tracing::error!("Failed to forward to {chat_id}: {e:?}"))
        .client_err()?;
        if let Some(comment) = options.comment.filter(|c| !c.trim().is_empty()) {
            let to = Destination {
                chat_id,
                topic: options.topic,
                ..Destination::default()
            };
            self.send_message(to, comment).await?;
        }
        Ok(sent.messages.iter().filter(|m| m.is_none()).count())
    }

    /// Your active sessions, in the order to show them (this app's first).
    pub async fn active_sessions(&self) -> Result<Vec<SessionEntry>, TdError> {
        let enums::Sessions::Sessions(sessions) = functions::get_active_sessions(self.client_id)
            .await
            .inspect_err(|e| tracing::error!("Failed to get active sessions: {e:?}"))
            .client_err()?;
        Ok(session_entries_from_td(&sessions.sessions))
    }

    /// Logs another device or app out of your account.
    pub async fn terminate_session(&self, session_id: i64) -> Result<(), TdError> {
        functions::terminate_session(session_id, self.client_id)
            .await
            .inspect_err(|e| tracing::error!("Failed to terminate session {session_id}: {e:?}"))
            .client_err()
    }

    /// Logs every other device and app out of your account.
    pub async fn terminate_other_sessions(&self) -> Result<(), TdError> {
        functions::terminate_all_other_sessions(self.client_id)
            .await
            .inspect_err(|e| tracing::error!("Failed to terminate other sessions: {e:?}"))
            .client_err()
    }

    /// The disk space Telegram's files and database take, with the chats
    /// that have the most files.
    pub async fn storage_usage(&self) -> Result<StorageUsage, TdError> {
        let enums::StorageStatisticsFast::StorageStatisticsFast(fast) =
            functions::get_storage_statistics_fast(self.client_id)
                .await
                .inspect_err(|e| tracing::error!("Failed to get storage statistics: {e:?}"))
                .client_err()?;
        let enums::StorageStatistics::StorageStatistics(stats) =
            functions::get_storage_statistics(STORAGE_CHAT_LIMIT, self.client_id)
                .await
                .inspect_err(|e| tracing::error!("Failed to get storage statistics: {e:?}"))
                .client_err()?;
        Ok(storage_usage_from_td(&fast, &stats, |chat_id| {
            self.store.name_from_chats(chat_id)
        }))
    }

    /// Deletes cached files: those of `chat_id` only when given, else all of
    /// them. Returns the bytes freed.
    pub async fn clear_cache(&self, chat_id: Option<i64>) -> Result<i64, TdError> {
        let enums::StorageStatistics::StorageStatistics(deleted) = functions::optimize_storage(
            0,
            0,
            0,
            0,
            Vec::new(),
            chat_id.into_iter().collect(),
            Vec::new(),
            true,
            0,
            self.client_id,
        )
        .await
        .inspect_err(|e| tracing::error!("Failed to clear the cache: {e:?}"))
        .client_err()?;
        Ok(deleted.size)
    }

    /// Trims the file cache to `max_size` bytes and deletes files unused for
    /// `max_age` seconds, as TDLib does on its own; 0 leaves either alone.
    pub async fn trim_cache(&self, max_size: i64, max_age: i32) -> Result<i64, TdError> {
        // TDLib's defaults (-1) would trim by the other limits too
        let size = if max_size > 0 { max_size } else { i64::MAX };
        let ttl = if max_age > 0 { max_age } else { i32::MAX };
        let enums::StorageStatistics::StorageStatistics(deleted) = functions::optimize_storage(
            size,
            ttl,
            i32::MAX,
            -1,
            Vec::new(),
            Vec::new(),
            Vec::new(),
            true,
            0,
            self.client_id,
        )
        .await
        .inspect_err(|e| tracing::error!("Failed to trim the cache: {e:?}"))
        .client_err()?;
        Ok(deleted.size)
    }

    /// Confirms a new login as yours.
    pub async fn confirm_session(&self, session_id: i64) -> Result<(), TdError> {
        functions::confirm_session(session_id, self.client_id)
            .await
            .inspect_err(|e| tracing::error!("Failed to confirm session {session_id}: {e:?}"))
            .client_err()
    }

    /// Saves one change to your own profile. TDLib then sends the updated
    /// user or full info, which the store picks up.
    pub async fn change_profile(&self, change: &ProfileChange) -> Result<(), TdError> {
        let id = self.client_id;
        match change {
            ProfileChange::Name {
                first_name,
                last_name,
            } => functions::set_name(first_name.clone(), last_name.clone(), id).await,
            ProfileChange::Bio(bio) => functions::set_bio(bio.clone(), id).await,
            ProfileChange::Username(username) => {
                functions::set_username(username.clone(), id).await
            }
        }
        .inspect_err(|e| tracing::warn!("Failed to change the profile ({change:?}): {e:?}"))
        .client_err()
    }

    /// Loads the full info a chat's profile shows (bio, description) into the
    /// store, with the user if it isn't known yet.
    pub async fn load_profile(&self, chat_id: i64) -> Result<(), TdError> {
        let Some(source) = self.store.profile_source(chat_id) else {
            return Ok(());
        };
        let log = |e: &tdlib_rs::types::Error| {
            tracing::error!("Failed to load profile of {chat_id}: {e:?}")
        };
        match source {
            ProfileSource::User(user_id) => {
                if !self.store.users().contains_key(&user_id) {
                    let User::User(user) = functions::get_user(user_id, self.client_id)
                        .await
                        .inspect_err(log)
                        .client_err()?;
                    self.store
                        .users()
                        .insert(user_id, user_record_from_td(&user));
                }
                let enums::UserFullInfo::UserFullInfo(info) =
                    functions::get_user_full_info(user_id, self.client_id)
                        .await
                        .inspect_err(log)
                        .client_err()?;
                self.store
                    .users_full_info()
                    .insert(user_id, user_full_record_from_td(&info));
            }
            ProfileSource::BasicGroup(group_id) => {
                let enums::BasicGroupFullInfo::BasicGroupFullInfo(info) =
                    functions::get_basic_group_full_info(group_id, self.client_id)
                        .await
                        .inspect_err(log)
                        .client_err()?;
                self.store
                    .basic_groups_full_info()
                    .insert(group_id, basic_group_full_record_from_td(&info));
            }
            ProfileSource::Supergroup(group_id) => {
                let enums::SupergroupFullInfo::SupergroupFullInfo(info) =
                    functions::get_supergroup_full_info(group_id, self.client_id)
                        .await
                        .inspect_err(log)
                        .client_err()?;
                self.store
                    .supergroups_full_info()
                    .insert(group_id, supergroup_full_record_from_td(&info));
            }
        }
        Ok(())
    }

    /// The topics of a forum chat, in topic list order.
    pub async fn get_forum_topics(&self, chat_id: i64) -> Result<Vec<TopicEntry>, TdError> {
        let mut topics: Vec<TopicEntry> = Vec::new();
        let (mut offset_date, mut offset_message_id, mut offset_topic_id) = (0, 0, 0);
        while topics.len() < MAX_TOPICS {
            let ForumTopics::ForumTopics(found) = functions::get_forum_topics(
                chat_id,
                String::new(),
                0,
                false,
                false,
                offset_date,
                offset_message_id,
                offset_topic_id,
                TOPICS_BATCH,
                self.client_id,
            )
            .await
            .inspect_err(|e| tracing::error!("Failed to get forum topics: {e:?}"))
            .client_err()?;
            let next = (
                found.next_offset_date,
                found.next_offset_message_id,
                found.next_offset_forum_topic_id,
            );
            let done = found.topics.is_empty()
                || next == (offset_date, offset_message_id, offset_topic_id)
                || topics.len() + found.topics.len() >= found.total_count as usize;
            topics.extend(found.topics.iter().map(topic_entry_from_td));
            if done {
                break;
            }
            (offset_date, offset_message_id, offset_topic_id) = next;
        }
        Ok(topics)
    }

    /// Fetches one batch of chat history, or of a forum topic's history.
    /// `offset` 0 means `from_message_id` and older; a negative offset includes
    /// newer messages (TDLib requires `limit >= -offset`).
    /// Returns the entries and whether more may follow.
    pub async fn get_chat_history_batch(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        from_message_id: i64,
        offset: i32,
        limit: i32,
    ) -> (Vec<MessageEntry>, bool) {
        let history = match topic_id {
            Some(topic_id) => {
                functions::get_forum_topic_history(
                    chat_id,
                    topic_id,
                    from_message_id,
                    offset,
                    limit,
                    self.client_id,
                )
                .await
            }
            None => {
                functions::get_chat_history(
                    chat_id,
                    from_message_id,
                    offset,
                    limit,
                    false,
                    self.client_id,
                )
                .await
            }
        };
        match history {
            Ok(Messages::Messages(messages)) => {
                let entries: Vec<MessageEntry> = messages
                    .messages
                    .into_iter()
                    .flatten()
                    .map(|m| message_entry_from_td(&m))
                    .collect();
                let has_more = entries.len() >= limit as usize;
                (entries, has_more)
            }
            Err(e) => {
                tracing::error!("Failed to get chat history: {e:?}");
                (Vec::new(), false)
            }
        }
    }

    /// Loads up to 100 older messages of the open chat into the store.
    pub async fn get_chat_history(&self, chat_id: i64) {
        const WINDOW: usize = 100;
        let expected_topic = self.store.open_topic_id();
        let start_len = self.store.open_chat_messages().len();

        while self.store.open_chat_messages().len() < start_len + WINDOW {
            if self.store.open_chat_id_i64() != chat_id
                || self.store.open_topic_id() != expected_topic
            {
                break;
            }
            let from_message_id = self.store.from_message_id();
            let (entries, has_more) = self
                .get_chat_history_batch(chat_id, expected_topic, from_message_id, 0, HISTORY_BATCH)
                .await;
            if self.store.open_chat_id_i64() != chat_id
                || self.store.open_topic_id() != expected_topic
            {
                break;
            }
            let Some(last) = entries.last() else {
                tracing::info!("No more messages to get");
                break;
            };
            self.store.set_from_message_id(last.id());
            self.store.open_chat_messages().insert_messages(entries);
            if !has_more {
                break;
            }
        }
    }

    /// Server-side search in a chat, or in one of its topics, with optional sender/date filters.
    pub async fn search_chat_messages(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
        query: String,
        filter: ChatSearchFilter,
        limit: i32,
    ) -> Result<Vec<MessageEntry>, TdError> {
        let sender_id = filter
            .sender_id
            .map(|id| message_sender_to_td(TdMessageSender::User(id)));
        match functions::search_chat_messages(
            chat_id,
            topic.map(message_topic_to_td), // None: all topics
            query,
            sender_id,
            0,
            0,
            limit,
            Some(SearchMessagesFilter::Empty),
            self.client_id,
        )
        .await
        {
            Ok(FoundChatMessages::FoundChatMessages(found)) => Ok(found
                .messages
                .iter()
                .map(message_entry_from_td)
                .filter(|m| filter.matches(m))
                .collect()),
            Err(e) => {
                tracing::error!("search_chat_messages failed: {e:?}");
                Err(client_error_from_td(e))
            }
        }
    }

    /// Searches messages across all chats (`tdlib` `searchMessages`).
    pub async fn search_global_messages(
        &self,
        query: String,
        limit: i32,
    ) -> Result<Vec<(i64, MessageEntry)>, TdError> {
        match functions::search_messages(
            None,
            query,
            String::new(),
            limit,
            Some(SearchMessagesFilter::Empty),
            None,
            0,
            0,
            self.client_id,
        )
        .await
        {
            Ok(enums::FoundMessages::FoundMessages(found)) => Ok(found
                .messages
                .iter()
                .map(|m| (m.chat_id, message_entry_from_td(m)))
                .collect()),
            Err(e) => {
                tracing::error!("search_global_messages failed: {e:?}");
                Err(client_error_from_td(e))
            }
        }
    }

    /// Finds the next unread mention (or reply to you) in `chat_id`.
    pub async fn next_unread_mention(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
    ) -> Result<Option<MessageEntry>, TdError> {
        match functions::search_chat_messages(
            chat_id,
            topic.map(message_topic_to_td),
            String::new(),
            None,
            0,
            0,
            1,
            Some(SearchMessagesFilter::UnreadMention),
            self.client_id,
        )
        .await
        {
            Ok(FoundChatMessages::FoundChatMessages(found)) => {
                Ok(found.messages.first().map(message_entry_from_td))
            }
            Err(e) => {
                tracing::error!("next_unread_mention failed: {e:?}");
                Err(client_error_from_td(e))
            }
        }
    }

    /// Finds the next message with an unread reaction in `chat_id`.
    pub async fn next_unread_reaction(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
    ) -> Result<Option<MessageEntry>, TdError> {
        match functions::search_chat_messages(
            chat_id,
            topic.map(message_topic_to_td),
            String::new(),
            None,
            0,
            0,
            1,
            Some(SearchMessagesFilter::UnreadReaction),
            self.client_id,
        )
        .await
        {
            Ok(FoundChatMessages::FoundChatMessages(found)) => {
                Ok(found.messages.first().map(message_entry_from_td))
            }
            Err(e) => {
                tracing::error!("next_unread_reaction failed: {e:?}");
                Err(client_error_from_td(e))
            }
        }
    }

    /// Searches shared media (photos, videos, files, links, music, voice, GIFs)
    /// in a chat or forum topic, paginated by `from_message_id`.
    pub async fn search_shared_media(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
        filter: SharedMediaFilter,
        from_message_id: i64,
        limit: i32,
    ) -> Result<Vec<MessageEntry>, TdError> {
        match functions::search_chat_messages(
            chat_id,
            topic.map(message_topic_to_td),
            String::new(),
            None,
            from_message_id,
            0,
            limit,
            Some(media_filter(filter)),
            self.client_id,
        )
        .await
        {
            Ok(FoundChatMessages::FoundChatMessages(found)) => {
                Ok(found.messages.iter().map(message_entry_from_td).collect())
            }
            Err(e) => {
                tracing::error!("search_shared_media failed: {e:?}");
                Err(client_error_from_td(e))
            }
        }
    }

    /// Counts the shared media of each kind in a chat or forum topic.
    pub async fn count_shared_media(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
    ) -> Result<MediaCounts, TdError> {
        let ChatMessageCounts::ChatMessageCounts(found) = functions::get_chat_message_counts(
            chat_id,
            topic.map(message_topic_to_td),
            SharedMediaFilter::ALL.map(media_filter).to_vec(),
            false,
            self.client_id,
        )
        .await
        .map_err(client_error_from_td)?;
        // In the order in which they were asked for
        Ok(SharedMediaFilter::ALL
            .into_iter()
            .zip(found.counts)
            .collect())
    }

    /// All pinned messages in a chat or one of its topics (paginated server
    /// search), newest first.
    pub async fn fetch_all_pinned_messages(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
    ) -> Vec<MessageEntry> {
        let in_topic = topic.is_some();
        let td_topic = topic.map(message_topic_to_td);
        let mut by_id: HashMap<i64, MessageEntry> = HashMap::new();
        let mut from_message_id: i64 = 0;
        loop {
            match functions::search_chat_messages(
                chat_id,
                td_topic.clone(),
                String::new(),
                None,
                from_message_id,
                0,
                100,
                Some(SearchMessagesFilter::Pinned),
                self.client_id,
            )
            .await
            {
                Ok(FoundChatMessages::FoundChatMessages(found)) => {
                    by_id.extend(
                        found
                            .messages
                            .iter()
                            .map(|m| (m.id, message_entry_from_td(m))),
                    );
                    let next = found.next_from_message_id;
                    if next == 0 || next == from_message_id {
                        break;
                    }
                    from_message_id = next;
                }
                Err(e) => {
                    tracing::error!("fetch_all_pinned_messages failed: {e:?}");
                    break;
                }
            }
        }
        // The chat's pinned message may be in another topic
        if by_id.is_empty() && !in_topic {
            match functions::get_chat_pinned_message(chat_id, self.client_id).await {
                Ok(enums::Message::Message(m)) => {
                    by_id.insert(m.id, message_entry_from_td(&m));
                }
                Err(e) => {
                    tracing::debug!(chat_id, error = ?e, "no pinned message");
                }
            }
        }
        let mut pins: Vec<MessageEntry> = by_id.into_values().collect();
        pins.sort_by_key(|m| std::cmp::Reverse(m.id()));
        pins
    }

    /// Queries an inline bot (e.g. `@gif`, `@pic`, `@vid`) by username in `chat_id`.
    pub async fn query_inline_bot(
        &self,
        chat_id: i64,
        bot_username: &str,
        query: &str,
        offset: &str,
    ) -> Result<InlineQueryResponse, TdError> {
        let enums::Chat::Chat(chat) =
            functions::search_public_chat(bot_username.to_owned(), self.client_id)
                .await
                .inspect_err(|e| tracing::warn!("Inline bot @{bot_username} not found: {e:?}"))
                .client_err()?;
        let bot_user_id = match chat.r#type {
            enums::ChatType::Private(p) => p.user_id,
            _ => {
                return Err(ClientError::new(
                    400,
                    t!("client-not-a-bot", name = bot_username),
                ));
            }
        };
        let enums::InlineQueryResults::InlineQueryResults(res) =
            functions::get_inline_query_results(
                bot_user_id,
                chat_id,
                None,
                query.to_owned(),
                offset.to_owned(),
                self.client_id,
            )
            .await
            .inspect_err(|e| {
                tracing::warn!("Inline query @{bot_username} '{query}' failed: {e:?}");
            })
            .client_err()?;
        Ok(InlineQueryResponse {
            query_id: res.inline_query_id,
            bot_username: bot_username.to_owned(),
            query: query.to_owned(),
            results: res.results.iter().map(inline_bot_result_from_td).collect(),
            next_offset: res.next_offset,
        })
    }

    /// Sends a chosen inline bot result.
    pub async fn send_inline_query_result(
        &self,
        to: Destination,
        query_id: i64,
        result_id: String,
    ) -> Result<MessageEntry, TdError> {
        let (reply_to, options) = (td_reply(&to), td_send_options(&to));
        match functions::send_inline_query_result_message(
            to.chat_id,
            to.topic.map(message_topic_to_td),
            reply_to,
            options,
            query_id,
            result_id,
            false,
            self.client_id,
        )
        .await
        {
            Ok(enums::Message::Message(message)) => Ok(message_entry_from_td(&message)),
            Err(e) => {
                tracing::error!("Failed to send inline query result: {e:?}");
                Err(client_error_from_td(e))
            }
        }
    }

    /// Sends a text message.
    pub async fn send_message(
        &self,
        to: Destination,
        message: String,
    ) -> Result<MessageEntry, TdError> {
        let formatted = self.parse_formatted_text(message).await;
        let content = text_content_with_preview(formatted, to.link_preview);
        self.send_content(to, content, t!("client-a-message")).await
    }

    async fn send_content(
        &self,
        to: Destination,
        content: InputMessageContent,
        what: &str,
    ) -> Result<MessageEntry, TdError> {
        let (reply_to, options) = (td_reply(&to), td_send_options(&to));
        match functions::send_message(
            to.chat_id,
            to.topic.map(message_topic_to_td),
            reply_to,
            options,
            content,
            self.client_id,
        )
        .await
        {
            Ok(enums::Message::Message(message)) => Ok(message_entry_from_td(&message)),
            Err(e) => {
                tracing::error!("Failed to send {what}: {e:?}");
                Err(client_error_from_td(e))
            }
        }
    }

    /// Parses Telegram Desktop-compatible Markdown (`**bold**`, `__italic__`,
    /// `~~strike~~`, `` `code` ``, ```` ```pre``` ````, `||spoiler||`) via TDLib's
    /// local `parseMarkdown`, falling back to plain text on error.
    async fn parse_formatted_text(&self, text: String) -> FormattedText {
        let raw = FormattedText {
            text,
            entities: vec![],
        };
        if raw.text.is_empty() {
            return raw;
        }
        match functions::parse_markdown(raw.clone(), self.client_id).await {
            Ok(enums::FormattedText::FormattedText(parsed)) => parsed,
            Err(_) => raw,
        }
    }

    async fn parse_caption(&self, caption: &str) -> Option<FormattedText> {
        if caption.trim().is_empty() {
            return None;
        }
        Some(self.parse_formatted_text(caption.to_owned()).await)
    }

    /// Sends local files with `caption` (none if empty), images as photos with
    /// [`SendAs::Photos`] and anything else as documents: in albums of at most
    /// [`ALBUM_SIZE`] (see [`send_groups`]), a single file on its own. The first file has
    /// the caption and the first album the reply. Every group is tried; the first error is
    /// returned.
    pub async fn send_files(
        &self,
        mut to: Destination,
        file_paths: Vec<String>,
        caption: String,
        send_as: SendAs,
    ) -> Result<(), TdError> {
        let mut caption = Some(caption);
        let mut first_error = None;
        for group in send_groups(&file_paths, send_as) {
            let caption = self
                .parse_caption(&caption.take().unwrap_or_default())
                .await;
            let to = Destination {
                reply_to: to.reply_to.take(),
                reply_quote: to.reply_quote.take(),
                ..to.clone()
            };
            let sent = if let [path] = group.as_slice() {
                let content = file_content(path.clone(), caption, send_as, to.media_spoiler);
                self.send_content(to, content, t!("client-a-file"))
                    .await
                    .map(|_| ())
            } else {
                let contents = group
                    .iter()
                    .enumerate()
                    .map(|(index, path)| {
                        file_content(
                            path.clone(),
                            if index == 0 { caption.clone() } else { None },
                            send_as,
                            to.media_spoiler,
                        )
                    })
                    .collect();
                functions::send_message_album(
                    to.chat_id,
                    to.topic.map(message_topic_to_td),
                    td_reply(&to),
                    td_send_options(&to),
                    contents,
                    self.client_id,
                )
                .await
                .map(|_| ())
                .inspect_err(|e| tracing::error!("Failed to send an album: {e:?}"))
                .client_err()
            };
            if let Err(e) = sent {
                first_error.get_or_insert(e);
            }
        }
        first_error.map_or(Ok(()), Err)
    }

    /// Sends a sticker.
    pub async fn send_sticker(
        &self,
        to: Destination,
        sticker: &StickerEntry,
    ) -> Result<MessageEntry, TdError> {
        let content = InputMessageContent::InputMessageSticker(InputMessageSticker {
            sticker: InputSticker {
                sticker: enums::InputFile::Id(InputFileId {
                    id: sticker.file_id,
                }),
                thumbnail: None,
                width: sticker.width,
                height: sticker.height,
            },
            emoji: sticker.emoji.clone(),
        });
        self.send_content(to, content, t!("client-a-sticker")).await
    }

    /// The installed sticker sets, without their stickers, and before them
    /// the recently sent stickers when there are any.
    pub async fn get_sticker_sets(&self) -> Result<Vec<StickerSetEntry>, TdError> {
        let StickerSets::StickerSets(installed) =
            functions::get_installed_sticker_sets(StickerType::Regular, self.client_id)
                .await
                .inspect_err(|e| tracing::error!("Failed to get sticker sets: {e:?}"))
                .client_err()?;
        let recent = match functions::get_recent_stickers(false, self.client_id).await {
            Ok(enums::Stickers::Stickers(recent)) => recent.stickers,
            Err(e) => {
                tracing::error!("Failed to get recent stickers: {e:?}");
                Vec::new()
            }
        };
        let recent = (!recent.is_empty())
            .then(|| StickerSetEntry::recent(recent.iter().map(sticker_entry_from_td).collect()));
        Ok(recent
            .into_iter()
            .chain(installed.sets.iter().map(sticker_set_info_from_td))
            .collect())
    }

    /// A sticker set with its stickers.
    pub async fn get_sticker_set(&self, set_id: i64) -> Result<StickerSetEntry, TdError> {
        match functions::get_sticker_set(set_id, self.client_id).await {
            Ok(enums::StickerSet::StickerSet(set)) => Ok(sticker_set_from_td(&set)),
            Err(e) => {
                tracing::error!("Failed to get sticker set {set_id}: {e:?}");
                Err(client_error_from_td(e))
            }
        }
    }

    /// Replaces the text of a message in the open chat, or the caption of a
    /// media message (an empty one removes it).
    pub async fn edit_message(&self, message_id: i64, message: String) -> Result<(), TdError> {
        let chat_id = self.store.open_chat_id().as_i64();
        let is_media = self
            .store
            .get_message(message_id)
            .is_some_and(|entry| entry.media().is_some());
        let edited = if is_media {
            let caption = self.parse_caption(&message).await;
            functions::edit_message_caption(chat_id, message_id, caption, false, self.client_id)
                .await
        } else {
            let formatted = self.parse_formatted_text(message).await;
            functions::edit_message_text(
                chat_id,
                message_id,
                text_content(formatted),
                self.client_id,
            )
            .await
        };
        match edited {
            Ok(_) => {
                tracing::info!("Message edited");
                Ok(())
            }
            Err(e) => {
                tracing::error!("Failed to edit message: {e:?}");
                Err(client_error_from_td(e))
            }
        }
    }

    /// Replaces the media attachment (and optional caption) of an existing sent message.
    pub async fn edit_message_media(
        &self,
        chat_id: i64,
        message_id: i64,
        path: String,
        send_as: SendAs,
        caption: String,
    ) -> Result<(), TdError> {
        let caption = self.parse_caption(&caption).await;
        let content = file_content(path, caption, send_as, false);
        functions::edit_message_media(chat_id, message_id, content, self.client_id)
            .await
            .map(|_| ())
            .inspect_err(|e| tracing::error!("Failed to edit message media: {e:?}"))
            .client_err()
    }

    /// Deletes messages of `chat_id`; `revoke` deletes them for everyone.
    pub async fn delete_messages(&self, chat_id: i64, message_ids: Vec<i64>, revoke: bool) {
        match functions::delete_messages(chat_id, message_ids, revoke, self.client_id).await {
            Ok(()) => tracing::info!("Messages deleted"),
            Err(e) => tracing::error!("Failed to delete messages: {e:?}"),
        }
    }

    /// Emoji reactions that can be added to a message, the most used first.
    /// Custom emoji and paid reactions are left out.
    pub async fn available_reactions(
        &self,
        chat_id: i64,
        message_id: i64,
    ) -> Result<Vec<String>, TdError> {
        let enums::AvailableReactions::AvailableReactions(available) =
            functions::get_message_available_reactions(chat_id, message_id, 8, self.client_id)
                .await
                .client_err()?;
        if available.unavailability_reason.is_some() {
            return Err(ClientError::new(400, t!("client-no-reactions").to_owned()));
        }
        let mut emoji: Vec<String> = Vec::new();
        for reaction in available
            .top_reactions
            .iter()
            .chain(&available.recent_reactions)
            .chain(&available.popular_reactions)
        {
            if let ReactionType::Emoji(reaction) = &reaction.r#type
                && !emoji.contains(&reaction.emoji)
            {
                emoji.push(reaction.emoji.clone());
            }
        }
        Ok(emoji)
    }

    /// Adds or removes our emoji reaction on a message.
    pub async fn set_reaction(
        &self,
        chat_id: i64,
        message_id: i64,
        emoji: String,
        add: bool,
    ) -> Result<(), TdError> {
        let reaction = ReactionType::Emoji(ReactionTypeEmoji { emoji });
        if add {
            functions::add_message_reaction(
                chat_id,
                message_id,
                reaction,
                false,
                true,
                self.client_id,
            )
            .await
            .client_err()
        } else {
            functions::remove_message_reaction(chat_id, message_id, reaction, self.client_id)
                .await
                .client_err()
        }
    }

    /// Pins or unpins a message.
    pub async fn set_pinned(
        &self,
        chat_id: i64,
        message_id: i64,
        pinned: bool,
        options: PinOptions,
    ) -> Result<(), TdError> {
        if pinned {
            functions::pin_chat_message(
                chat_id,
                message_id,
                options.silent,
                options.only_for_self,
                self.client_id,
            )
            .await
            .client_err()
        } else {
            functions::unpin_chat_message(chat_id, message_id, self.client_id)
                .await
                .client_err()
        }
    }

    /// An HTTPS link to a message; only supergroups and channels have them.
    pub async fn message_link(&self, chat_id: i64, message_id: i64) -> Result<String, TdError> {
        let enums::MessageLink::MessageLink(link) = functions::get_message_link(
            chat_id,
            message_id,
            0,
            0,
            String::new(),
            false,
            false,
            self.client_id,
        )
        .await
        .client_err()?;
        Ok(link.link)
    }

    /// Lets TDLib acknowledge sent messages early.
    pub async fn use_quick_ack(&self) {
        self.set_bool_option("use_quick_ack", true).await;
    }

    /// Shows the user online.
    pub async fn online(&self) {
        self.set_bool_option("online", true).await;
    }

    /// Shows the user offline.
    pub async fn offline(&self) {
        self.set_bool_option("online", false).await;
    }

    /// Turns animated emoji off or on.
    pub async fn disable_animated_emoji(&self, disable: bool) {
        self.set_bool_option("disable_animated_emoji", disable)
            .await;
    }

    /// Asks TDLib to announce new messages worth a notification as
    /// [`Notification::NewMessage`], honoring the chats' notification settings.
    pub async fn enable_notifications(&self) {
        match functions::set_option(
            "notification_group_count_max".to_owned(),
            Some(OptionValue::Integer(OptionValueInteger {
                value: NOTIFICATION_GROUP_COUNT_MAX,
            })),
            self.client_id,
        )
        .await
        {
            Ok(()) => tracing::info!("Enabled notifications"),
            Err(e) => tracing::error!("Failed to enable notifications: {e:?}"),
        }
    }

    async fn set_bool_option(&self, name: &str, value: bool) {
        match functions::set_option(
            name.to_owned(),
            Some(OptionValue::Boolean(OptionValueBoolean { value })),
            self.client_id,
        )
        .await
        {
            Ok(()) => tracing::info!("Set option {name} = {value}"),
            Err(e) => tracing::error!("Failed to set option {name}: {e:?}"),
        }
    }

    /// Fetches official Telegram sponsored messages for a channel chat.
    #[cfg(feature = "sponsored-messages")]
    pub async fn get_chat_sponsored_messages(
        &self,
        chat_id: i64,
    ) -> Result<Vec<tgrs_core::model::SponsoredMessage>, TdError> {
        let enums::SponsoredMessages::SponsoredMessages(res) =
            functions::get_chat_sponsored_messages(chat_id, self.client_id)
                .await
                .client_err()?;
        Ok(res
            .messages
            .iter()
            .map(crate::convert::sponsored_message_from_td)
            .collect())
    }

    /// Reports to Telegram that a sponsored message in `chat_id` was viewed.
    #[cfg(feature = "sponsored-messages")]
    pub async fn view_sponsored_message(&self, chat_id: i64, message_id: i64) {
        if let Err(e) = functions::view_messages(
            chat_id,
            vec![message_id],
            Some(MessageSource::ChatHistory),
            true,
            self.client_id,
        )
        .await
        {
            tracing::debug!(
                chat_id,
                message_id,
                error = %e.message,
                "failed to mark sponsored message viewed"
            );
        }
    }

    /// Reports to Telegram that the user clicked a sponsored message in `chat_id`.
    #[cfg(feature = "sponsored-messages")]
    pub async fn click_sponsored_message(
        &self,
        chat_id: i64,
        message_id: i64,
        is_media_click: bool,
    ) -> Result<(), TdError> {
        functions::click_chat_sponsored_message(
            chat_id,
            message_id,
            is_media_click,
            false,
            self.client_id,
        )
        .await
        .client_err()
    }

    /// Mutes `chat_id` for `duration_secs` (`0` = unmute).
    #[cfg(feature = "timed-ttl")]
    pub async fn mute_chat_for(&self, chat_id: i64, duration_secs: i32) -> Result<(), TdError> {
        let enums::Chat::Chat(chat) = functions::get_chat(chat_id, self.client_id)
            .await
            .client_err()?;
        let mut settings = chat.notification_settings;
        settings.use_default_mute_for = false;
        settings.mute_for = duration_secs.max(0);
        functions::set_chat_notification_settings(chat_id, settings, self.client_id)
            .await
            .client_err()
    }

    /// Sets per-chat auto-delete TTL (seconds; `0` disables).
    #[cfg(feature = "timed-ttl")]
    pub async fn set_chat_auto_delete_time(
        &self,
        chat_id: i64,
        ttl_secs: i32,
    ) -> Result<(), TdError> {
        functions::set_chat_message_auto_delete_time(chat_id, ttl_secs.max(0), self.client_id)
            .await
            .client_err()
    }

    /// Gets global default auto-delete TTL (seconds).
    #[cfg(feature = "timed-ttl")]
    pub async fn get_default_auto_delete_time(&self) -> Result<i32, TdError> {
        let enums::MessageAutoDeleteTime::MessageAutoDeleteTime(t) =
            functions::get_default_message_auto_delete_time(self.client_id)
                .await
                .client_err()?;
        Ok(t.time)
    }

    /// Sets global default auto-delete TTL (seconds).
    #[cfg(feature = "timed-ttl")]
    pub async fn set_default_auto_delete_time(&self, ttl_secs: i32) -> Result<(), TdError> {
        functions::set_default_message_auto_delete_time(
            tdlib_rs::types::MessageAutoDeleteTime {
                time: ttl_secs.max(0),
            },
            self.client_id,
        )
        .await
        .client_err()
    }

    /// Gets account self-destruct inactivity period in days.
    #[cfg(feature = "timed-ttl")]
    pub async fn get_account_ttl_days(&self) -> Result<i32, TdError> {
        let enums::AccountTtl::AccountTtl(t) = functions::get_account_ttl(self.client_id)
            .await
            .client_err()?;
        Ok(t.days)
    }

    /// Sets account self-destruct inactivity period in days.
    #[cfg(feature = "timed-ttl")]
    pub async fn set_account_ttl_days(&self, days: i32) -> Result<(), TdError> {
        functions::set_account_ttl(
            tdlib_rs::types::AccountTtl { days: days.max(30) },
            self.client_id,
        )
        .await
        .client_err()
    }

    /// Lists users who read `message_id` in `chat_id`.
    #[cfg(feature = "timed-ttl")]
    pub async fn get_message_read_participants(
        &self,
        chat_id: i64,
        message_id: i64,
    ) -> Result<Vec<tgrs_core::model::ReadParticipant>, TdError> {
        let enums::MessageViewers::MessageViewers(v) =
            functions::get_message_viewers(chat_id, message_id, self.client_id)
                .await
                .client_err()?;
        Ok(v.viewers
            .into_iter()
            .map(|r| tgrs_core::model::ReadParticipant {
                user_id: r.user_id,
                read_date: r.view_date,
            })
            .collect())
    }

    /// Lists all contacts in the user's Telegram address book.
    #[cfg(feature = "contacts")]
    pub async fn get_contacts(&self) -> Result<Vec<tgrs_core::model::ContactRecord>, TdError> {
        let enums::Users::Users(users) =
            functions::get_contacts(self.client_id).await.client_err()?;
        let mut out = Vec::with_capacity(users.user_ids.len());
        for uid in users.user_ids {
            if let Ok(User::User(u)) = functions::get_user(uid, self.client_id).await {
                let rec = user_record_from_td(&u);
                out.push(tgrs_core::model::ContactRecord {
                    user_id: rec.id,
                    first_name: rec.first_name,
                    last_name: rec.last_name,
                    phone_number: rec.phone_number,
                    username: rec.active_usernames.first().cloned().unwrap_or_default(),
                    is_online: rec.status.is_online(),
                });
            }
        }
        out.sort_by_key(|c| c.full_name().to_ascii_lowercase());
        Ok(out)
    }

    /// Adds or updates a Telegram contact.
    #[cfg(feature = "contacts")]
    pub async fn add_contact(
        &self,
        user_id: Option<i64>,
        phone: String,
        first_name: String,
        last_name: String,
    ) -> Result<(), TdError> {
        let contact = tdlib_rs::types::ImportedContact {
            phone_number: phone,
            first_name,
            last_name,
            note: tdlib_rs::types::FormattedText::default(),
        };
        functions::add_contact(user_id.unwrap_or(0), contact, false, self.client_id)
            .await
            .client_err()
    }

    /// Deletes a Telegram contact by user id.
    #[cfg(feature = "contacts")]
    pub async fn delete_contact(&self, user_id: i64) -> Result<(), TdError> {
        functions::remove_contacts(vec![user_id], self.client_id)
            .await
            .client_err()
    }

    /// Shares a contact card into `to`.
    #[cfg(feature = "contacts")]
    pub async fn share_contact(
        &self,
        to: Destination,
        contact: tgrs_core::model::MessageContact,
    ) -> Result<MessageEntry, TdError> {
        let content =
            InputMessageContent::InputMessageContact(tdlib_rs::types::InputMessageContact {
                contact: tdlib_rs::types::Contact {
                    phone_number: contact.phone_number,
                    first_name: contact.first_name,
                    last_name: contact.last_name,
                    vcard: String::new(),
                    user_id: contact.user_id,
                },
            });
        self.send_content(to, content, "contact").await
    }

    /// Sends a scheduled text message to `to`.
    #[cfg(feature = "scheduled-messages")]
    pub async fn send_scheduled_message(
        &self,
        to: Destination,
        text: String,
        spec: tgrs_core::model::ScheduleSpec,
    ) -> Result<MessageEntry, TdError> {
        let formatted = self.parse_formatted_text(text).await;
        let content = text_content_with_preview(formatted, to.link_preview);
        let scheduling_state = match spec {
            tgrs_core::model::ScheduleSpec::At(ts) => {
                tdlib_rs::enums::MessageSchedulingState::SendAtDate(
                    tdlib_rs::types::MessageSchedulingStateSendAtDate {
                        send_date: ts,
                        repeat_period: 0,
                    },
                )
            }
            tgrs_core::model::ScheduleSpec::WhenOnline => {
                tdlib_rs::enums::MessageSchedulingState::SendWhenOnline
            }
        };
        let options = Some(tdlib_rs::types::MessageSendOptions {
            disable_notification: to.silent,
            scheduling_state: Some(scheduling_state),
            ..Default::default()
        });
        let reply_to = td_reply(&to);
        match functions::send_message(
            to.chat_id,
            to.topic.map(message_topic_to_td),
            reply_to,
            options,
            content,
            self.client_id,
        )
        .await
        {
            Ok(enums::Message::Message(message)) => Ok(message_entry_from_td(&message)),
            Err(e) => Err(client_error_from_td(e)),
        }
    }

    /// Lists pending scheduled messages for `chat_id`.
    #[cfg(feature = "scheduled-messages")]
    pub async fn get_scheduled_messages(
        &self,
        chat_id: i64,
    ) -> Result<Vec<tgrs_core::model::ScheduledMessageEntry>, TdError> {
        let enums::Messages::Messages(list) =
            functions::get_chat_scheduled_messages(chat_id, self.client_id)
                .await
                .client_err()?;
        Ok(list
            .messages
            .into_iter()
            .flatten()
            .map(|m| {
                let schedule_date = match &m.scheduling_state {
                    Some(tdlib_rs::enums::MessageSchedulingState::SendAtDate(d)) => d.send_date,
                    Some(tdlib_rs::enums::MessageSchedulingState::SendWhenOnline) => {
                        tgrs_core::model::SEND_WHEN_ONLINE
                    }
                    _ => m.date,
                };
                tgrs_core::model::ScheduledMessageEntry {
                    message: message_entry_from_td(&m),
                    schedule_date,
                }
            })
            .collect())
    }

    /// Immediately dispatches scheduled messages.
    #[cfg(feature = "scheduled-messages")]
    pub async fn send_scheduled_now(
        &self,
        chat_id: i64,
        message_ids: Vec<i64>,
    ) -> Result<(), TdError> {
        for id in message_ids {
            functions::edit_message_scheduling_state(chat_id, id, None, self.client_id)
                .await
                .client_err()?;
        }
        Ok(())
    }

    /// Deletes pending scheduled messages.
    #[cfg(feature = "scheduled-messages")]
    pub async fn delete_scheduled_messages(
        &self,
        chat_id: i64,
        message_ids: Vec<i64>,
    ) -> Result<(), TdError> {
        functions::delete_messages(chat_id, message_ids, true, self.client_id)
            .await
            .client_err()
    }

    /// Presses a bot inline keyboard callback button and returns the bot's answer.
    #[cfg(feature = "bot-keyboards")]
    pub async fn get_bot_callback_answer(
        &self,
        chat_id: i64,
        message_id: i64,
        data: Vec<u8>,
    ) -> Result<tgrs_core::model::CallbackAnswer, TdError> {
        let payload = tdlib_rs::enums::CallbackQueryPayload::Data(
            tdlib_rs::types::CallbackQueryPayloadData {
                data: String::from_utf8_lossy(&data).into_owned(),
            },
        );
        let tdlib_rs::enums::CallbackQueryAnswer::CallbackQueryAnswer(ans) =
            functions::get_callback_query_answer(chat_id, message_id, payload, self.client_id)
                .await
                .client_err()?;
        Ok(tgrs_core::model::CallbackAnswer {
            message: (!ans.text.is_empty()).then_some(ans.text),
            alert: ans.show_alert,
            url: (!ans.url.is_empty()).then_some(ans.url),
        })
    }

    /// Lists websites logged in via Telegram Login Widget.
    #[cfg(feature = "extended-profile")]
    pub async fn get_web_authorizations(
        &self,
    ) -> Result<Vec<tgrs_core::model::WebAuthorization>, TdError> {
        let tdlib_rs::enums::ConnectedWebsites::ConnectedWebsites(list) =
            functions::get_connected_websites(self.client_id)
                .await
                .client_err()?;
        Ok(list
            .websites
            .into_iter()
            .map(|w| tgrs_core::model::WebAuthorization {
                hash: w.id,
                domain: w.domain_name,
                browser: w.browser,
                platform: w.platform,
                region: w.location,
                date_active: w.last_active_date,
            })
            .collect())
    }

    /// Disconnects one connected website.
    #[cfg(feature = "extended-profile")]
    pub async fn reset_web_authorization(&self, hash: i64) -> Result<(), TdError> {
        functions::disconnect_website(hash, self.client_id)
            .await
            .client_err()
    }

    /// Disconnects all connected websites.
    #[cfg(feature = "extended-profile")]
    pub async fn reset_all_web_authorizations(&self) -> Result<(), TdError> {
        functions::disconnect_all_websites(self.client_id)
            .await
            .client_err()
    }

    /// Updates or clears the user's birthday.
    #[cfg(feature = "extended-profile")]
    pub async fn update_birthday(
        &self,
        birthday: Option<tgrs_core::model::Birthdate>,
    ) -> Result<(), TdError> {
        let td_bday = birthday.map(|b| tdlib_rs::types::Birthdate {
            day: b.day,
            month: b.month,
            year: b.year.unwrap_or(0),
        });
        functions::set_birthdate(td_bday, self.client_id)
            .await
            .client_err()
    }

    /// Links or unlinks a personal channel on the user's profile.
    #[cfg(feature = "extended-profile")]
    pub async fn update_personal_channel(&self, channel_id: Option<i64>) -> Result<(), TdError> {
        functions::set_personal_chat(channel_id.unwrap_or(0), self.client_id)
            .await
            .client_err()
    }

    /// Sets or clears the user's profile accent color.
    #[cfg(feature = "extended-profile")]
    pub async fn update_profile_color(&self, color_id: Option<i32>) -> Result<(), TdError> {
        functions::set_profile_accent_color(color_id.unwrap_or(-1), 0, self.client_id)
            .await
            .client_err()
    }

    /// Lists cloud themes (requires the native `grammers` backend; TDLib does not expose cloud theme CRUD).
    #[cfg(feature = "tdesktop-theme")]
    pub async fn get_cloud_themes(&self) -> Result<Vec<tgrs_core::model::CloudTheme>, TdError> {
        Err(TdError::new(
            501,
            "Cloud themes require the native grammers backend",
        ))
    }

    /// Installs a cloud theme (requires the native `grammers` backend).
    #[cfg(feature = "tdesktop-theme")]
    pub async fn install_cloud_theme(
        &self,
        _id: i64,
        _access_hash: i64,
        _is_dark: bool,
    ) -> Result<(), TdError> {
        Err(TdError::new(
            501,
            "Cloud themes require the native grammers backend",
        ))
    }

    /// Creates a cloud theme (requires the native `grammers` backend).
    #[cfg(feature = "tdesktop-theme")]
    pub async fn create_cloud_theme(
        &self,
        _draft: tgrs_core::model::CloudThemeDraft,
    ) -> Result<tgrs_core::model::CloudTheme, TdError> {
        Err(TdError::new(
            501,
            "Cloud theme editor requires the native grammers backend",
        ))
    }

    /// Updates a cloud theme (requires the native `grammers` backend).
    #[cfg(feature = "tdesktop-theme")]
    pub async fn update_cloud_theme(
        &self,
        _id: i64,
        _access_hash: i64,
        _draft: tgrs_core::model::CloudThemeDraft,
    ) -> Result<tgrs_core::model::CloudTheme, TdError> {
        Err(TdError::new(
            501,
            "Cloud theme editor requires the native grammers backend",
        ))
    }

    /// Saves or unsaves a cloud theme (requires the native `grammers` backend).
    #[cfg(feature = "tdesktop-theme")]
    pub async fn save_cloud_theme(
        &self,
        _id: i64,
        _access_hash: i64,
        _unsave: bool,
    ) -> Result<(), TdError> {
        Err(TdError::new(
            501,
            "Cloud themes require the native grammers backend",
        ))
    }
}

/// How TDLib names a kind of shared media.
fn media_filter(filter: SharedMediaFilter) -> SearchMessagesFilter {
    match filter {
        SharedMediaFilter::Photos => SearchMessagesFilter::Photo,
        SharedMediaFilter::Videos => SearchMessagesFilter::Video,
        SharedMediaFilter::Files => SearchMessagesFilter::Document,
        SharedMediaFilter::Links => SearchMessagesFilter::Url,
        SharedMediaFilter::Music => SearchMessagesFilter::Audio,
        SharedMediaFilter::Voice => SearchMessagesFilter::VoiceNote,
        SharedMediaFilter::Gifs => SearchMessagesFilter::Animation,
    }
}

/// Whether `state` waits for something only the user knows.
fn asks(state: &AuthorizationState) -> bool {
    matches!(
        state,
        AuthorizationState::WaitPhoneNumber
            | AuthorizationState::WaitEmailAddress(_)
            | AuthorizationState::WaitEmailCode(_)
            | AuthorizationState::WaitCode(_)
            | AuthorizationState::WaitRegistration(_)
            | AuthorizationState::WaitPassword(_)
    )
}

/// Downloads files; cheap to copy into background tasks.
#[derive(Debug, Clone, Copy)]
pub struct Files {
    client_id: i32,
}

impl Files {
    /// Stops downloading a file, keeping what was downloaded to resume.
    pub async fn pause(&self, file_id: i32) -> Result<(), TdError> {
        functions::cancel_download_file(file_id, false, self.client_id)
            .await
            .inspect_err(|e| tracing::error!("Failed to pause download {file_id}: {e:?}"))
            .client_err()
    }

    /// Stops downloading a file and deletes what was downloaded of it.
    pub async fn cancel(&self, file_id: i32) -> Result<(), TdError> {
        self.pause(file_id).await?;
        functions::delete_file(file_id, self.client_id)
            .await
            .inspect_err(|e| tracing::error!("Failed to delete file {file_id}: {e:?}"))
            .client_err()
    }

    /// Downloads a file completely and returns its local path.
    pub async fn download(&self, file_id: i32) -> Result<String, TdError> {
        match functions::download_file(file_id, 32, 0, 0, true, self.client_id).await {
            Ok(enums::File::File(file)) => {
                tracing::info!("File downloaded: {:?}", file.local.path);
                Ok(file.local.path)
            }
            Err(e) => {
                tracing::error!("Failed to download file {file_id}: {e:?}");
                Err(client_error_from_td(e))
            }
        }
    }
}

fn td_reply(to: &Destination) -> Option<InputMessageReplyTo> {
    to.reply_to.map(|message_id| {
        let mut input = reply_to_message_to_input_td(&TdMessageReplyToMessage {
            chat_id: 0,
            message_id,
            quote: to.reply_quote.as_ref().map(|q| q.text.clone()),
        });
        if let (Some(td_quote), Some(q)) = (&mut input.quote, &to.reply_quote) {
            td_quote.position = q.position;
        }
        InputMessageReplyTo::Message(input)
    })
}

fn td_send_options(to: &Destination) -> Option<tdlib_rs::types::MessageSendOptions> {
    to.silent.then(|| tdlib_rs::types::MessageSendOptions {
        disable_notification: true,
        ..Default::default()
    })
}

/// A local file with `caption`: as a photo when it's an image to send as
/// one, otherwise as a document.
fn file_content(
    file_path: String,
    caption: Option<FormattedText>,
    send_as: SendAs,
    has_spoiler: bool,
) -> InputMessageContent {
    if send_as == SendAs::Photos && is_photo(&file_path) {
        photo_content(file_path, caption, has_spoiler)
    } else {
        document_content(file_path, caption)
    }
}

/// A local image as a photo, with `caption` unless it's blank. Telegram
/// finds its size.
fn photo_content(
    file_path: String,
    caption: Option<FormattedText>,
    has_spoiler: bool,
) -> InputMessageContent {
    InputMessageContent::InputMessagePhoto(InputMessagePhoto {
        photo: tdlib_rs::types::InputPhoto {
            photo: enums::InputFile::Local(InputFileLocal { path: file_path }),
            thumbnail: None,
            video: None,
            added_sticker_file_ids: Vec::new(),
            width: 0,
            height: 0,
        },
        caption,
        show_caption_above_media: false,
        self_destruct_type: None,
        has_spoiler,
    })
}

/// A local file as a document, with `caption` unless it's blank.
fn document_content(file_path: String, caption: Option<FormattedText>) -> InputMessageContent {
    InputMessageContent::InputMessageDocument(InputMessageDocument {
        document: tdlib_rs::types::InputDocument {
            document: enums::InputFile::Local(InputFileLocal { path: file_path }),
            thumbnail: None,
            disable_content_type_detection: true,
        },
        caption,
    })
}

fn text_content(text: FormattedText) -> InputMessageContent {
    text_content_with_preview(text, LinkPreviewOptions::default())
}

fn text_content_with_preview(
    text: FormattedText,
    preview: LinkPreviewOptions,
) -> InputMessageContent {
    let link_preview_options =
        (preview != LinkPreviewOptions::default()).then(|| tdlib_rs::types::LinkPreviewOptions {
            is_disabled: preview.is_disabled,
            url: String::new(),
            force_small_media: preview.prefer_small_media,
            force_large_media: false,
            show_above_text: preview.show_above_text,
        });
    InputMessageContent::InputMessageText(InputMessageText {
        text,
        link_preview_options,
        clear_draft: true,
    })
}
