//! Backend-agnostic Telegram client facade for `tgrs`.
//!
//! Exposes a single [`Client`], [`Requests`], [`Files`], [`store::Store`], and
//! [`BackendCapabilities`] surface across compiled Telegram backends (`grammers` via
//! `tgrs-engine` by default; `tdlib` via `tgrs-tdlib`). No backend-specific types
//! escape this crate.

use std::sync::Arc;

use tokio::sync::mpsc::UnboundedSender;

pub use tgrs_core::client::{
    Authenticator, BackendCapabilities, BackendKind, ClientParams, CodeSent, ConnectionState,
    Detour, Login, LoginDetails, Notification, Proxy, ProxyKind, TdLogging, Unattended,
};
pub use tgrs_core::model::{
    ALBUM_SIZE, BlockedSender, ChatSearchFilter, ClientError, Destination, ForwardOptions,
    InlineQueryResponse, LinkPreviewOptions, MediaCounts, MessageEntry, MessageTopicRef,
    NotificationOption, NotificationSettings, NotificationTarget, PinOptions, PrivacyRules,
    PrivacySetting, PrivacySettings, ProfileChange, ReportStep, SendAs, SessionEntry,
    SharedMediaFilter, SponsoredMessage, StickerEntry, StickerSetEntry, StorageUsage, TdChatList,
    TdMessageSender, TextQuote, TopicEntry, album_groups, is_photo, send_groups,
};
pub use tgrs_core::{model, store, syntax};

use crate::store::Store;

#[cfg(test)]
mod tests;

/// Returns the list of Telegram backends compiled into this binary.
pub fn compiled_backends() -> Vec<BackendKind> {
    vec![
        #[cfg(feature = "grammers")]
        BackendKind::Grammers,
        #[cfg(feature = "tdlib")]
        BackendKind::Tdlib,
    ]
}

/// Returns the default compiled backend, if any (`grammers` takes priority when both are built).
pub fn default_backend() -> Option<BackendKind> {
    compiled_backends().into_iter().next()
}

/// Returns a descriptive error explaining why `backend` cannot be opened.
fn unavailable_error(backend: BackendKind) -> ClientError {
    let compiled = compiled_backends();
    if compiled.is_empty() {
        ClientError::unavailable(format!(
            "no Telegram backend is compiled into this build (requested `{backend}`; rebuild with `--features tdlib` or `--features grammers`)"
        ))
    } else {
        let names: Vec<&str> = compiled.iter().map(|b| b.as_str()).collect();
        ClientError::unavailable(format!(
            "Telegram backend `{backend}` is not compiled into this build (available: {})",
            names.join(", ")
        ))
    }
}

/// Configures backend-specific logging before creating a client.
///
/// Only TDLib has a separate C log stream; for `grammers` or builds without
/// `tdlib`, this is a no-op.
pub fn configure_logging(backend: BackendKind, logging: &TdLogging) -> Result<(), ClientError> {
    match backend {
        #[cfg(feature = "tdlib")]
        BackendKind::Tdlib => tgrs_tdlib::client::configure_logging(logging),
        #[cfg(not(feature = "tdlib"))]
        BackendKind::Tdlib => {
            let _ = logging;
            Ok(())
        }
        BackendKind::Grammers => {
            let _ = logging;
            Ok(())
        }
    }
}

/// Capabilities of a compiled backend, or `None` when not compiled in.
pub fn capabilities_for(backend: BackendKind) -> Option<BackendCapabilities> {
    match backend {
        #[cfg(feature = "tdlib")]
        BackendKind::Tdlib => Some(tgrs_tdlib::client::tdlib_capabilities()),
        #[cfg(not(feature = "tdlib"))]
        BackendKind::Tdlib => None,
        #[cfg(feature = "grammers")]
        BackendKind::Grammers => Some(tgrs_engine::client::engine_capabilities()),
        #[cfg(not(feature = "grammers"))]
        BackendKind::Grammers => None,
    }
}

enum ClientInner {
    #[cfg(feature = "tdlib")]
    Tdlib(Box<tgrs_tdlib::client::Client>),
    #[cfg(feature = "grammers")]
    Grammers(tgrs_engine::client::Client),
    #[cfg(not(any(feature = "tdlib", feature = "grammers")))]
    #[allow(dead_code)]
    Unavailable(BackendKind),
}

/// A started Telegram backend client: authenticates, drives the update loop into
/// [`Store`], and clones out [`Requests`] / [`Files`] handles.
pub struct Client {
    inner: ClientInner,
    store: Arc<Store>,
}

impl Client {
    /// Opens a client for the backend selected in `params.backend`.
    ///
    /// Returns [`ClientError`] when the requested backend is not compiled into
    /// the current binary.
    pub fn open(store: Arc<Store>, params: ClientParams) -> Result<Self, ClientError> {
        let _ = &store;
        match params.backend {
            #[cfg(feature = "tdlib")]
            BackendKind::Tdlib => {
                let inner = Box::new(tgrs_tdlib::client::Client::new(Arc::clone(&store), params));
                Ok(Self {
                    inner: ClientInner::Tdlib(inner),
                    store,
                })
            }
            #[cfg(feature = "grammers")]
            BackendKind::Grammers => {
                let inner = tgrs_engine::client::Client::open(Arc::clone(&store), params)?;
                Ok(Self {
                    inner: ClientInner::Grammers(inner),
                    store,
                })
            }
            #[allow(unreachable_patterns)]
            other => Err(unavailable_error(other)),
        }
    }

    /// Capabilities of the active backend.
    pub fn capabilities(&self) -> BackendCapabilities {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            ClientInner::Tdlib(c) => c.capabilities(),
            #[cfg(feature = "grammers")]
            ClientInner::Grammers(c) => c.capabilities(),
            #[cfg(not(any(feature = "tdlib", feature = "grammers")))]
            ClientInner::Unavailable(backend) => BackendCapabilities {
                backend: *backend,
                ..BackendCapabilities::default()
            },
        }
    }

    /// The shared in-memory store.
    pub fn store(&self) -> &Arc<Store> {
        &self.store
    }

    /// Clones a request handle usable from background tasks.
    pub fn requests(&self) -> Requests {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            ClientInner::Tdlib(c) => Requests {
                inner: RequestsInner::Tdlib(c.requests()),
            },
            #[cfg(feature = "grammers")]
            ClientInner::Grammers(c) => Requests {
                inner: RequestsInner::Grammers(c.requests()),
            },
            #[cfg(not(any(feature = "tdlib", feature = "grammers")))]
            ClientInner::Unavailable(backend) => Requests {
                inner: RequestsInner::Unavailable(*backend),
            },
        }
    }

    /// Whether the client has completed authorization.
    pub fn is_authorized(&self) -> bool {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            ClientInner::Tdlib(c) => c.is_authorized(),
            #[cfg(feature = "grammers")]
            ClientInner::Grammers(c) => c.is_authorized(),
            #[cfg(not(any(feature = "tdlib", feature = "grammers")))]
            ClientInner::Unavailable(_) => false,
        }
    }

    /// Whether the local session/database is encrypted.
    pub fn is_database_encrypted(&self) -> bool {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            ClientInner::Tdlib(c) => c.is_database_encrypted(),
            #[cfg(feature = "grammers")]
            ClientInner::Grammers(c) => c.is_database_encrypted(),
            #[cfg(not(any(feature = "tdlib", feature = "grammers")))]
            ClientInner::Unavailable(_) => false,
        }
    }

    /// Starts receiving updates into [`Store`] and forwarding notifications to `notify`.
    pub fn start(&mut self, notify: UnboundedSender<Notification>) {
        match &mut self.inner {
            #[cfg(feature = "tdlib")]
            ClientInner::Tdlib(c) => c.start(notify),
            #[cfg(feature = "grammers")]
            ClientInner::Grammers(c) => c.start(notify),
            #[cfg(not(any(feature = "tdlib", feature = "grammers")))]
            ClientInner::Unavailable(_) => {
                let _ = notify;
            }
        }
    }

    /// Waits for the update loop to shut down after [`Self::close`].
    pub async fn join(&mut self) {
        match &mut self.inner {
            #[cfg(feature = "tdlib")]
            ClientInner::Tdlib(c) => c.join().await,
            #[cfg(feature = "grammers")]
            ClientInner::Grammers(c) => c.join().await,
            #[cfg(not(any(feature = "tdlib", feature = "grammers")))]
            ClientInner::Unavailable(_) => {}
        }
    }

    /// Configures per-client backend logging (TDLib log stream; no-op for `grammers`).
    pub async fn set_logging(&self, logging: &TdLogging) {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            ClientInner::Tdlib(c) => c.set_logging(logging).await,
            #[cfg(feature = "grammers")]
            ClientInner::Grammers(_) => {
                let _ = logging;
            }
            #[cfg(not(any(feature = "tdlib", feature = "grammers")))]
            ClientInner::Unavailable(_) => {
                let _ = logging;
            }
        }
    }

    /// Drives the interactive authorization flow until ready or closed.
    pub async fn authorize(&mut self, auth: &mut impl Authenticator) {
        match &mut self.inner {
            #[cfg(feature = "tdlib")]
            ClientInner::Tdlib(c) => c.authorize(auth).await,
            #[cfg(feature = "grammers")]
            ClientInner::Grammers(c) => c.authorize(auth).await,
            #[cfg(not(any(feature = "tdlib", feature = "grammers")))]
            ClientInner::Unavailable(b) => {
                auth.report_error(&unavailable_error(*b).message);
            }
        }
    }

    /// Re-encrypts the backend's local session/database with `key`.
    pub async fn set_database_encryption_key(&mut self, key: String) -> Result<(), ClientError> {
        match &mut self.inner {
            #[cfg(feature = "tdlib")]
            ClientInner::Tdlib(c) => c.set_database_encryption_key(key).await,
            #[cfg(feature = "grammers")]
            ClientInner::Grammers(c) => c.set_database_encryption_key(key).await,
            #[cfg(not(any(feature = "tdlib", feature = "grammers")))]
            ClientInner::Unavailable(b) => {
                let _ = key;
                Err(unavailable_error(*b))
            }
        }
    }

    /// Closes the client, preserving local session state.
    pub async fn close(&mut self) {
        match &mut self.inner {
            #[cfg(feature = "tdlib")]
            ClientInner::Tdlib(c) => c.close().await,
            #[cfg(feature = "grammers")]
            ClientInner::Grammers(c) => c.close().await,
            #[cfg(not(any(feature = "tdlib", feature = "grammers")))]
            ClientInner::Unavailable(_) => {}
        }
    }

    /// Signs out of Telegram and destroys the local session.
    pub async fn log_out(&mut self) {
        match &mut self.inner {
            #[cfg(feature = "tdlib")]
            ClientInner::Tdlib(c) => c.log_out().await,
            #[cfg(feature = "grammers")]
            ClientInner::Grammers(c) => c.log_out().await,
            #[cfg(not(any(feature = "tdlib", feature = "grammers")))]
            ClientInner::Unavailable(_) => {}
        }
    }

    /// Fetches the logged-in user into [`Store`].
    pub async fn get_me(&self) {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            ClientInner::Tdlib(c) => c.get_me().await,
            #[cfg(feature = "grammers")]
            ClientInner::Grammers(c) => c.get_me().await,
            #[cfg(not(any(feature = "tdlib", feature = "grammers")))]
            ClientInner::Unavailable(_) => {}
        }
    }

    /// Enables quick acknowledgement where supported.
    pub async fn use_quick_ack(&self) {
        self.requests().use_quick_ack().await;
    }

    /// Reports the client as online.
    pub async fn online(&self) {
        self.requests().online().await;
    }

    /// Reports the client as offline (called when closing).
    pub async fn offline(&self) {
        self.requests().offline().await;
    }

    /// Disables animated emoji substitution where supported.
    pub async fn disable_animated_emoji(&self, disable: bool) {
        self.requests().disable_animated_emoji(disable).await;
    }

    /// Enables server notification updates.
    pub async fn enable_notifications(&self) {
        self.requests().enable_notifications().await;
    }

    /// Loads up to `limit` more chats of `chat_list`.
    pub async fn load_chats(&self, chat_list: TdChatList, limit: i32) -> bool {
        self.requests().load_chats(chat_list, limit).await
    }
}

#[derive(Debug, Clone)]
enum RequestsInner {
    #[cfg(feature = "tdlib")]
    Tdlib(tgrs_tdlib::client::Requests),
    #[cfg(feature = "grammers")]
    Grammers(tgrs_engine::client::Requests),
    #[cfg(not(any(feature = "tdlib", feature = "grammers")))]
    Unavailable(BackendKind),
}

macro_rules! delegate_req_result {
    ($self:expr, $method:ident ( $($arg:expr),* $(,)? )) => {
        match &$self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.$method($($arg),*).await,
            #[cfg(feature = "grammers")]
            RequestsInner::Grammers(r) => r.$method($($arg),*).await,
            #[cfg(not(any(feature = "tdlib", feature = "grammers")))]
            RequestsInner::Unavailable(b) => {
                let _ = ($($arg,)*);
                Err(unavailable_error(*b))
            }
        }
    };
}

macro_rules! delegate_req_val {
    ($self:expr, $fallback:expr, $method:ident ( $($arg:expr),* $(,)? )) => {
        match &$self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.$method($($arg),*).await,
            #[cfg(feature = "grammers")]
            RequestsInner::Grammers(r) => r.$method($($arg),*).await,
            #[cfg(not(any(feature = "tdlib", feature = "grammers")))]
            RequestsInner::Unavailable(_) => {
                let _ = ($($arg,)*);
                $fallback
            }
        }
    };
}

/// Cheaply cloneable request handle for background tasks.
#[derive(Debug, Clone)]
pub struct Requests {
    inner: RequestsInner,
}

impl Requests {
    /// Capabilities of the active backend.
    pub fn capabilities(&self) -> BackendCapabilities {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.capabilities(),
            #[cfg(feature = "grammers")]
            RequestsInner::Grammers(r) => r.capabilities(),
            #[cfg(not(any(feature = "tdlib", feature = "grammers")))]
            RequestsInner::Unavailable(backend) => BackendCapabilities {
                backend: *backend,
                ..BackendCapabilities::default()
            },
        }
    }

    /// Returns a file-transfer handle usable from background tasks.
    pub fn files(&self) -> Files {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => Files {
                inner: FilesInner::Tdlib(r.files()),
            },
            #[cfg(feature = "grammers")]
            RequestsInner::Grammers(r) => Files {
                inner: FilesInner::Grammers(Box::new(r.files())),
            },
            #[cfg(not(any(feature = "tdlib", feature = "grammers")))]
            RequestsInner::Unavailable(backend) => Files {
                inner: FilesInner::Unavailable(*backend),
            },
        }
    }

    /// Loads up to `limit` more chats of `chat_list`.
    pub async fn load_chats(&self, chat_list: TdChatList, limit: i32) -> bool {
        delegate_req_val!(self, false, load_chats(chat_list, limit))
    }

    /// Marks the open chat's unread messages as read.
    pub async fn view_all_messages(&self) {
        delegate_req_val!(self, (), view_all_messages())
    }

    /// Mutes or unmutes a chat.
    pub async fn set_chat_muted(&self, chat_id: i64, muted: bool) -> Result<(), ClientError> {
        delegate_req_result!(self, set_chat_muted(chat_id, muted))
    }

    /// Fetches notification settings for all scopes and optionally `chat_id`.
    pub async fn notification_settings(
        &self,
        chat_id: Option<i64>,
    ) -> Result<NotificationSettings, ClientError> {
        delegate_req_result!(self, notification_settings(chat_id))
    }

    /// Updates a scope or chat notification option.
    pub async fn set_notification_option(
        &self,
        target: NotificationTarget,
        option: NotificationOption,
        value: Option<bool>,
    ) -> Result<(), ClientError> {
        delegate_req_result!(self, set_notification_option(target, option, value))
    }

    /// Fetches Telegram's server-side privacy settings.
    pub async fn privacy_settings(&self) -> Result<PrivacySettings, ClientError> {
        delegate_req_result!(self, privacy_settings())
    }

    /// Updates a server-side privacy setting.
    pub async fn set_privacy_rules(
        &self,
        setting: PrivacySetting,
        rules: &PrivacyRules,
    ) -> Result<(), ClientError> {
        delegate_req_result!(self, set_privacy_rules(setting, rules))
    }

    /// Updates read-date privacy visibility.
    pub async fn set_show_read_date(&self, show: bool) -> Result<(), ClientError> {
        delegate_req_result!(self, set_show_read_date(show))
    }

    /// Sends a typing indicator to `chat_id` (and optional forum topic).
    pub async fn send_typing(&self, chat_id: i64, topic: Option<MessageTopicRef>) {
        delegate_req_val!(self, (), send_typing(chat_id, topic))
    }

    /// Moves a chat to or from the Archive list.
    pub async fn set_chat_archived(&self, chat_id: i64, archived: bool) -> Result<(), ClientError> {
        delegate_req_result!(self, set_chat_archived(chat_id, archived))
    }

    /// Pins or unpins a chat in its list.
    pub async fn set_chat_pinned(&self, chat_id: i64, pinned: bool) -> Result<(), ClientError> {
        delegate_req_result!(self, set_chat_pinned(chat_id, pinned))
    }

    /// Saves or clears a chat or topic draft.
    pub async fn set_draft(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        text: &str,
    ) -> Result<(), ClientError> {
        delegate_req_result!(self, set_draft(chat_id, topic_id, text))
    }

    /// Reorders pinned chats in the Main or Archive list.
    pub async fn set_pinned_chats(
        &self,
        archived: bool,
        chat_ids: Vec<i64>,
    ) -> Result<(), ClientError> {
        delegate_req_result!(self, set_pinned_chats(archived, chat_ids))
    }

    /// Marks a chat read or unread.
    pub async fn set_chat_read(
        &self,
        chat_id: i64,
        read: bool,
        last_message_id: i64,
    ) -> Result<(), ClientError> {
        delegate_req_result!(self, set_chat_read(chat_id, read, last_message_id))
    }

    /// Leaves a group or channel.
    pub async fn leave_chat(&self, chat_id: i64) -> Result<(), ClientError> {
        delegate_req_result!(self, leave_chat(chat_id))
    }

    /// Deletes a chat.
    pub async fn delete_chat(&self, chat_id: i64) -> Result<(), ClientError> {
        delegate_req_result!(self, delete_chat(chat_id))
    }

    /// Clears a chat's message history.
    pub async fn clear_chat_history(
        &self,
        chat_id: i64,
        for_everyone: bool,
    ) -> Result<(), ClientError> {
        delegate_req_result!(self, clear_chat_history(chat_id, for_everyone))
    }

    /// Looks up a public chat by `@username`.
    pub async fn search_public_chat(&self, username: &str) -> Result<i64, ClientError> {
        delegate_req_result!(self, search_public_chat(username))
    }

    /// Blocks or unblocks a sender.
    pub async fn set_sender_blocked(
        &self,
        sender: TdMessageSender,
        blocked: bool,
    ) -> Result<(), ClientError> {
        delegate_req_result!(self, set_sender_blocked(sender, blocked))
    }

    /// Blocks or unblocks a private chat peer.
    pub async fn set_chat_blocked(&self, chat_id: i64, blocked: bool) -> Result<(), ClientError> {
        delegate_req_result!(self, set_chat_blocked(chat_id, blocked))
    }

    /// Lists blocked senders.
    pub async fn blocked_senders(&self) -> Result<Vec<BlockedSender>, ClientError> {
        delegate_req_result!(self, blocked_senders())
    }

    /// Advances a report flow on a chat or messages.
    pub async fn report_chat(
        &self,
        chat_id: i64,
        option_id: &str,
        message_ids: Vec<i64>,
        text: &str,
    ) -> Result<ReportStep, ClientError> {
        delegate_req_result!(self, report_chat(chat_id, option_id, message_ids, text))
    }

    /// Forwards messages to another chat.
    pub async fn forward_messages(
        &self,
        chat_id: i64,
        from_chat_id: i64,
        message_ids: Vec<i64>,
        options: ForwardOptions,
    ) -> Result<usize, ClientError> {
        delegate_req_result!(
            self,
            forward_messages(chat_id, from_chat_id, message_ids, options)
        )
    }

    /// Lists active sessions.
    pub async fn active_sessions(&self) -> Result<Vec<SessionEntry>, ClientError> {
        delegate_req_result!(self, active_sessions())
    }

    /// Terminates one active session.
    pub async fn terminate_session(&self, session_id: i64) -> Result<(), ClientError> {
        delegate_req_result!(self, terminate_session(session_id))
    }

    /// Terminates all other active sessions.
    pub async fn terminate_other_sessions(&self) -> Result<(), ClientError> {
        delegate_req_result!(self, terminate_other_sessions())
    }

    /// Fetches local cache / storage usage statistics.
    pub async fn storage_usage(&self) -> Result<StorageUsage, ClientError> {
        delegate_req_result!(self, storage_usage())
    }

    /// Clears cached files for `chat_id` or globally.
    pub async fn clear_cache(&self, chat_id: Option<i64>) -> Result<i64, ClientError> {
        delegate_req_result!(self, clear_cache(chat_id))
    }

    /// Trims cached files by maximum size and age.
    pub async fn trim_cache(&self, max_size: i64, max_age: i32) -> Result<i64, ClientError> {
        delegate_req_result!(self, trim_cache(max_size, max_age))
    }

    /// Confirms an unconfirmed login session.
    pub async fn confirm_session(&self, session_id: i64) -> Result<(), ClientError> {
        delegate_req_result!(self, confirm_session(session_id))
    }

    /// Applies one edit to the logged-in user's profile.
    pub async fn change_profile(&self, change: &ProfileChange) -> Result<(), ClientError> {
        delegate_req_result!(self, change_profile(change))
    }

    /// Loads full profile info for `chat_id` into [`Store`].
    pub async fn load_profile(&self, chat_id: i64) -> Result<(), ClientError> {
        delegate_req_result!(self, load_profile(chat_id))
    }

    /// Fetches topics of a forum chat.
    pub async fn get_forum_topics(&self, chat_id: i64) -> Result<Vec<TopicEntry>, ClientError> {
        delegate_req_result!(self, get_forum_topics(chat_id))
    }

    /// Fetches a batch of chat or forum-topic history.
    pub async fn get_chat_history_batch(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        from_message_id: i64,
        offset: i32,
        limit: i32,
    ) -> (Vec<MessageEntry>, bool) {
        delegate_req_val!(
            self,
            (Vec::new(), false),
            get_chat_history_batch(chat_id, topic_id, from_message_id, offset, limit)
        )
    }

    /// Searches messages inside `chat_id` (or one of its topics), with optional sender/date filters.
    pub async fn search_chat_messages(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
        query: String,
        filter: ChatSearchFilter,
        limit: i32,
    ) -> Result<Vec<MessageEntry>, ClientError> {
        delegate_req_result!(
            self,
            search_chat_messages(chat_id, topic, query, filter, limit)
        )
    }

    /// Searches messages globally across all chats.
    pub async fn search_global_messages(
        &self,
        query: String,
        limit: i32,
    ) -> Result<Vec<(i64, MessageEntry)>, ClientError> {
        delegate_req_result!(self, search_global_messages(query, limit))
    }

    /// Finds the next unread mention or reply in `chat_id`.
    pub async fn next_unread_mention(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
    ) -> Result<Option<MessageEntry>, ClientError> {
        delegate_req_result!(self, next_unread_mention(chat_id, topic))
    }

    /// Finds the next message with an unread reaction in `chat_id`.
    pub async fn next_unread_reaction(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
    ) -> Result<Option<MessageEntry>, ClientError> {
        delegate_req_result!(self, next_unread_reaction(chat_id, topic))
    }

    /// Searches shared media in a chat or topic.
    pub async fn search_shared_media(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
        filter: SharedMediaFilter,
        from_message_id: i64,
        limit: i32,
    ) -> Result<Vec<MessageEntry>, ClientError> {
        delegate_req_result!(
            self,
            search_shared_media(chat_id, topic, filter, from_message_id, limit)
        )
    }

    /// Counts the shared media of each kind in a chat or topic.
    pub async fn count_shared_media(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
    ) -> Result<MediaCounts, ClientError> {
        delegate_req_result!(self, count_shared_media(chat_id, topic))
    }

    /// Fetches all pinned messages in a chat or topic.
    pub async fn fetch_all_pinned_messages(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
    ) -> Vec<MessageEntry> {
        delegate_req_val!(self, Vec::new(), fetch_all_pinned_messages(chat_id, topic))
    }

    /// Queries an inline bot by username.
    pub async fn query_inline_bot(
        &self,
        chat_id: i64,
        bot_username: &str,
        query: &str,
        offset: &str,
    ) -> Result<InlineQueryResponse, ClientError> {
        delegate_req_result!(self, query_inline_bot(chat_id, bot_username, query, offset))
    }

    /// Sends a chosen inline query result.
    pub async fn send_inline_query_result(
        &self,
        to: Destination,
        query_id: i64,
        result_id: String,
    ) -> Result<MessageEntry, ClientError> {
        delegate_req_result!(self, send_inline_query_result(to, query_id, result_id))
    }

    /// Sends a text message.
    pub async fn send_message(
        &self,
        to: Destination,
        message: String,
    ) -> Result<MessageEntry, ClientError> {
        delegate_req_result!(self, send_message(to, message))
    }

    /// Sends local files with an optional caption.
    pub async fn send_files(
        &self,
        to: Destination,
        file_paths: Vec<String>,
        caption: String,
        send_as: SendAs,
    ) -> Result<(), ClientError> {
        delegate_req_result!(self, send_files(to, file_paths, caption, send_as))
    }

    /// Sends a sticker.
    pub async fn send_sticker(
        &self,
        to: Destination,
        sticker: &StickerEntry,
    ) -> Result<MessageEntry, ClientError> {
        delegate_req_result!(self, send_sticker(to, sticker))
    }

    /// Lists installed sticker sets (and recent stickers).
    pub async fn get_sticker_sets(&self) -> Result<Vec<StickerSetEntry>, ClientError> {
        delegate_req_result!(self, get_sticker_sets())
    }

    /// Loads one sticker set with its stickers.
    pub async fn get_sticker_set(&self, set_id: i64) -> Result<StickerSetEntry, ClientError> {
        delegate_req_result!(self, get_sticker_set(set_id))
    }

    /// Edits a message's text or caption.
    pub async fn edit_message(&self, message_id: i64, message: String) -> Result<(), ClientError> {
        delegate_req_result!(self, edit_message(message_id, message))
    }

    /// Replaces the media attachment (and optional caption) of an existing sent message.
    pub async fn edit_message_media(
        &self,
        chat_id: i64,
        message_id: i64,
        path: String,
        send_as: SendAs,
        caption: String,
    ) -> Result<(), ClientError> {
        delegate_req_result!(
            self,
            edit_message_media(chat_id, message_id, path, send_as, caption)
        )
    }

    /// Deletes messages in `chat_id`.
    pub async fn delete_messages(&self, chat_id: i64, message_ids: Vec<i64>, revoke: bool) {
        delegate_req_val!(self, (), delete_messages(chat_id, message_ids, revoke))
    }

    /// Lists available emoji reactions for a message.
    pub async fn available_reactions(
        &self,
        chat_id: i64,
        message_id: i64,
    ) -> Result<Vec<String>, ClientError> {
        delegate_req_result!(self, available_reactions(chat_id, message_id))
    }

    /// Adds or removes a reaction on a message.
    pub async fn set_reaction(
        &self,
        chat_id: i64,
        message_id: i64,
        emoji: String,
        add: bool,
    ) -> Result<(), ClientError> {
        delegate_req_result!(self, set_reaction(chat_id, message_id, emoji, add))
    }

    /// Pins or unpins a message.
    pub async fn set_pinned(
        &self,
        chat_id: i64,
        message_id: i64,
        pinned: bool,
        options: PinOptions,
    ) -> Result<(), ClientError> {
        delegate_req_result!(self, set_pinned(chat_id, message_id, pinned, options))
    }

    /// Fetches a message's public HTTPS link.
    pub async fn message_link(&self, chat_id: i64, message_id: i64) -> Result<String, ClientError> {
        delegate_req_result!(self, message_link(chat_id, message_id))
    }

    /// Enables quick acks where supported.
    pub async fn use_quick_ack(&self) {
        delegate_req_val!(self, (), use_quick_ack())
    }

    /// Reports the user online.
    pub async fn online(&self) {
        delegate_req_val!(self, (), online())
    }

    /// Reports the user offline.
    pub async fn offline(&self) {
        delegate_req_val!(self, (), offline())
    }

    /// Disables animated emoji substitution where supported.
    pub async fn disable_animated_emoji(&self, disable: bool) {
        delegate_req_val!(self, (), disable_animated_emoji(disable))
    }

    /// Enables notification updates.
    pub async fn enable_notifications(&self) {
        delegate_req_val!(self, (), enable_notifications())
    }

    /// Fetches official Telegram sponsored messages for a public channel.
    #[cfg(feature = "sponsored-messages")]
    pub async fn get_chat_sponsored_messages(
        &self,
        chat_id: i64,
    ) -> Result<Vec<SponsoredMessage>, ClientError> {
        delegate_req_result!(self, get_chat_sponsored_messages(chat_id))
    }

    /// Reports that a sponsored message was viewed.
    #[cfg(feature = "sponsored-messages")]
    pub async fn view_sponsored_message(&self, chat_id: i64, message_id: i64) {
        delegate_req_val!(self, (), view_sponsored_message(chat_id, message_id))
    }

    /// Reports that a sponsored message was clicked.
    #[cfg(feature = "sponsored-messages")]
    pub async fn click_sponsored_message(
        &self,
        chat_id: i64,
        message_id: i64,
        is_media_click: bool,
    ) -> Result<(), ClientError> {
        delegate_req_result!(
            self,
            click_sponsored_message(chat_id, message_id, is_media_click)
        )
    }

    /// Mutes `chat_id` for `duration_secs` (`0` = unmute).
    #[cfg(feature = "timed-ttl")]
    pub async fn mute_chat_for(&self, chat_id: i64, duration_secs: i32) -> Result<(), ClientError> {
        delegate_req_result!(self, mute_chat_for(chat_id, duration_secs))
    }

    /// Sets per-chat auto-delete TTL (seconds; `0` disables).
    #[cfg(feature = "timed-ttl")]
    pub async fn set_chat_auto_delete_time(
        &self,
        chat_id: i64,
        ttl_secs: i32,
    ) -> Result<(), ClientError> {
        delegate_req_result!(self, set_chat_auto_delete_time(chat_id, ttl_secs))
    }

    /// Gets the global default auto-delete TTL (seconds).
    #[cfg(feature = "timed-ttl")]
    pub async fn get_default_auto_delete_time(&self) -> Result<i32, ClientError> {
        delegate_req_result!(self, get_default_auto_delete_time())
    }

    /// Sets the global default auto-delete TTL (seconds).
    #[cfg(feature = "timed-ttl")]
    pub async fn set_default_auto_delete_time(&self, ttl_secs: i32) -> Result<(), ClientError> {
        delegate_req_result!(self, set_default_auto_delete_time(ttl_secs))
    }

    /// Gets the account self-destruct inactivity period in days.
    #[cfg(feature = "timed-ttl")]
    pub async fn get_account_ttl_days(&self) -> Result<i32, ClientError> {
        delegate_req_result!(self, get_account_ttl_days())
    }

    /// Sets the account self-destruct inactivity period in days.
    #[cfg(feature = "timed-ttl")]
    pub async fn set_account_ttl_days(&self, days: i32) -> Result<(), ClientError> {
        delegate_req_result!(self, set_account_ttl_days(days))
    }

    /// Lists users who read `message_id` in `chat_id`.
    #[cfg(feature = "timed-ttl")]
    pub async fn get_message_read_participants(
        &self,
        chat_id: i64,
        message_id: i64,
    ) -> Result<Vec<tgrs_core::model::ReadParticipant>, ClientError> {
        delegate_req_result!(self, get_message_read_participants(chat_id, message_id))
    }

    /// Lists all contacts in the user's Telegram address book.
    #[cfg(feature = "contacts")]
    pub async fn get_contacts(&self) -> Result<Vec<tgrs_core::model::ContactRecord>, ClientError> {
        delegate_req_result!(self, get_contacts())
    }

    /// Adds or updates a Telegram contact.
    #[cfg(feature = "contacts")]
    pub async fn add_contact(
        &self,
        user_id: Option<i64>,
        phone: String,
        first_name: String,
        last_name: String,
    ) -> Result<(), ClientError> {
        delegate_req_result!(self, add_contact(user_id, phone, first_name, last_name))
    }

    /// Deletes a Telegram contact by user id.
    #[cfg(feature = "contacts")]
    pub async fn delete_contact(&self, user_id: i64) -> Result<(), ClientError> {
        delegate_req_result!(self, delete_contact(user_id))
    }

    /// Shares a contact card into `to`.
    #[cfg(feature = "contacts")]
    pub async fn share_contact(
        &self,
        to: Destination,
        contact: tgrs_core::model::MessageContact,
    ) -> Result<MessageEntry, ClientError> {
        delegate_req_result!(self, share_contact(to, contact))
    }

    /// Sends a scheduled message to `to`.
    #[cfg(feature = "scheduled-messages")]
    pub async fn send_scheduled_message(
        &self,
        to: Destination,
        text: String,
        spec: tgrs_core::model::ScheduleSpec,
    ) -> Result<MessageEntry, ClientError> {
        delegate_req_result!(self, send_scheduled_message(to, text, spec))
    }

    /// Lists pending scheduled messages in `chat_id`.
    #[cfg(feature = "scheduled-messages")]
    pub async fn get_scheduled_messages(
        &self,
        chat_id: i64,
    ) -> Result<Vec<tgrs_core::model::ScheduledMessageEntry>, ClientError> {
        delegate_req_result!(self, get_scheduled_messages(chat_id))
    }

    /// Immediately dispatches scheduled messages.
    #[cfg(feature = "scheduled-messages")]
    pub async fn send_scheduled_now(
        &self,
        chat_id: i64,
        message_ids: Vec<i64>,
    ) -> Result<(), ClientError> {
        delegate_req_result!(self, send_scheduled_now(chat_id, message_ids))
    }

    /// Deletes pending scheduled messages.
    #[cfg(feature = "scheduled-messages")]
    pub async fn delete_scheduled_messages(
        &self,
        chat_id: i64,
        message_ids: Vec<i64>,
    ) -> Result<(), ClientError> {
        delegate_req_result!(self, delete_scheduled_messages(chat_id, message_ids))
    }

    /// Presses a bot inline keyboard callback button and returns the bot's answer.
    #[cfg(feature = "bot-keyboards")]
    pub async fn get_bot_callback_answer(
        &self,
        chat_id: i64,
        message_id: i64,
        data: Vec<u8>,
    ) -> Result<tgrs_core::model::CallbackAnswer, ClientError> {
        delegate_req_result!(self, get_bot_callback_answer(chat_id, message_id, data))
    }

    /// Lists websites logged in via Telegram Login Widget.
    #[cfg(feature = "extended-profile")]
    pub async fn get_web_authorizations(
        &self,
    ) -> Result<Vec<tgrs_core::model::WebAuthorization>, ClientError> {
        delegate_req_result!(self, get_web_authorizations())
    }

    /// Disconnects one connected website.
    #[cfg(feature = "extended-profile")]
    pub async fn reset_web_authorization(&self, hash: i64) -> Result<(), ClientError> {
        delegate_req_result!(self, reset_web_authorization(hash))
    }

    /// Disconnects all connected websites.
    #[cfg(feature = "extended-profile")]
    pub async fn reset_all_web_authorizations(&self) -> Result<(), ClientError> {
        delegate_req_result!(self, reset_all_web_authorizations())
    }

    /// Updates or clears the logged-in user's birthday.
    #[cfg(feature = "extended-profile")]
    pub async fn update_birthday(
        &self,
        birthday: Option<tgrs_core::model::Birthdate>,
    ) -> Result<(), ClientError> {
        delegate_req_result!(self, update_birthday(birthday))
    }

    /// Links or unlinks a personal channel on the user's profile.
    #[cfg(feature = "extended-profile")]
    pub async fn update_personal_channel(
        &self,
        channel_id: Option<i64>,
    ) -> Result<(), ClientError> {
        delegate_req_result!(self, update_personal_channel(channel_id))
    }

    /// Sets or clears the user's profile accent color.
    #[cfg(feature = "extended-profile")]
    pub async fn update_profile_color(&self, color_id: Option<i32>) -> Result<(), ClientError> {
        delegate_req_result!(self, update_profile_color(color_id))
    }

    /// Lists cloud themes installed or available on the account.
    #[cfg(feature = "tdesktop-theme")]
    pub async fn get_cloud_themes(&self) -> Result<Vec<tgrs_core::model::CloudTheme>, ClientError> {
        delegate_req_result!(self, get_cloud_themes())
    }

    /// Installs a cloud theme on the account.
    #[cfg(feature = "tdesktop-theme")]
    pub async fn install_cloud_theme(
        &self,
        id: i64,
        access_hash: i64,
        is_dark: bool,
    ) -> Result<(), ClientError> {
        delegate_req_result!(self, install_cloud_theme(id, access_hash, is_dark))
    }

    /// Creates a new Telegram Cloud Theme.
    #[cfg(feature = "tdesktop-theme")]
    pub async fn create_cloud_theme(
        &self,
        draft: tgrs_core::model::CloudThemeDraft,
    ) -> Result<tgrs_core::model::CloudTheme, ClientError> {
        delegate_req_result!(self, create_cloud_theme(draft))
    }

    /// Updates an existing Telegram Cloud Theme.
    #[cfg(feature = "tdesktop-theme")]
    pub async fn update_cloud_theme(
        &self,
        id: i64,
        access_hash: i64,
        draft: tgrs_core::model::CloudThemeDraft,
    ) -> Result<tgrs_core::model::CloudTheme, ClientError> {
        delegate_req_result!(self, update_cloud_theme(id, access_hash, draft))
    }

    /// Saves or unsaves a cloud theme on the account.
    #[cfg(feature = "tdesktop-theme")]
    pub async fn save_cloud_theme(
        &self,
        id: i64,
        access_hash: i64,
        unsave: bool,
    ) -> Result<(), ClientError> {
        delegate_req_result!(self, save_cloud_theme(id, access_hash, unsave))
    }
}

#[derive(Debug, Clone)]
enum FilesInner {
    #[cfg(feature = "tdlib")]
    Tdlib(tgrs_tdlib::client::Files),
    #[cfg(feature = "grammers")]
    Grammers(Box<tgrs_engine::client::Files>),
    #[cfg(not(any(feature = "tdlib", feature = "grammers")))]
    Unavailable(BackendKind),
}

/// File transfer handle usable from background tasks.
#[derive(Debug, Clone)]
pub struct Files {
    inner: FilesInner,
}

impl Files {
    /// Pauses an active download, keeping partial data.
    pub async fn pause(&self, file_id: i32) -> Result<(), ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            FilesInner::Tdlib(f) => f.pause(file_id).await,
            #[cfg(feature = "grammers")]
            FilesInner::Grammers(f) => f.pause(file_id).await,
            #[cfg(not(any(feature = "tdlib", feature = "grammers")))]
            FilesInner::Unavailable(b) => {
                let _ = file_id;
                Err(unavailable_error(*b))
            }
        }
    }

    /// Cancels an active download and removes partial data.
    pub async fn cancel(&self, file_id: i32) -> Result<(), ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            FilesInner::Tdlib(f) => f.cancel(file_id).await,
            #[cfg(feature = "grammers")]
            FilesInner::Grammers(f) => f.cancel(file_id).await,
            #[cfg(not(any(feature = "tdlib", feature = "grammers")))]
            FilesInner::Unavailable(b) => {
                let _ = file_id;
                Err(unavailable_error(*b))
            }
        }
    }

    /// Downloads a file to completion and returns its local path.
    pub async fn download(&self, file_id: i32) -> Result<String, ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            FilesInner::Tdlib(f) => f.download(file_id).await,
            #[cfg(feature = "grammers")]
            FilesInner::Grammers(f) => f.download(file_id).await,
            #[cfg(not(any(feature = "tdlib", feature = "grammers")))]
            FilesInner::Unavailable(b) => {
                let _ = file_id;
                Err(unavailable_error(*b))
            }
        }
    }
}
