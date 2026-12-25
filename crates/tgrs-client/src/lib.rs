//! Backend-agnostic Telegram client facade for `tgrs`.
//!
//! Exposes a single [`Client`], [`Requests`], [`Files`], [`store::Store`], and
//! [`BackendCapabilities`] surface across compiled Telegram backends (`tdlib` by
//! default; `grammers` once `tgrs-engine` lands). No backend-specific types escape
//! this crate.

use std::sync::Arc;

use tokio::sync::mpsc::UnboundedSender;

pub use tgrs_core::client::{
    Authenticator, BackendCapabilities, BackendKind, ClientParams, Login, Notification, Proxy,
    ProxyKind, TdLogging, Unattended,
};
pub use tgrs_core::model::{
    ALBUM_SIZE, BlockedSender, ClientError, Destination, InlineQueryResponse, MessageEntry,
    MessageTopicRef, NotificationOption, NotificationSettings, NotificationTarget, PrivacyRules,
    PrivacySetting, PrivacySettings, ProfileChange, ReportStep, SendAs, SessionEntry,
    SharedMediaFilter, SponsoredMessage, StickerEntry, StickerSetEntry, StorageUsage, TdChatList,
    TdMessageSender, TopicEntry, album_groups, is_photo, send_groups,
};
pub use tgrs_core::store;

use crate::store::Store;

#[cfg(test)]
mod tests;

/// Returns the list of Telegram backends compiled into this binary.
pub fn compiled_backends() -> Vec<BackendKind> {
    vec![
        #[cfg(feature = "tdlib")]
        BackendKind::Tdlib,
    ]
}

/// Returns the default compiled backend, if any.
pub fn default_backend() -> Option<BackendKind> {
    compiled_backends().into_iter().next()
}

/// Returns a descriptive error explaining why `backend` cannot be opened.
fn unavailable_error(backend: BackendKind) -> ClientError {
    let compiled = compiled_backends();
    if compiled.is_empty() {
        ClientError::unavailable(format!(
            "no Telegram backend is compiled into this build (requested `{backend}`; rebuild with `--features tdlib`)"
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
/// Only TDLib has a separate C log stream; for other backends or builds without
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
        BackendKind::Grammers => None,
    }
}

enum ClientInner {
    #[cfg(feature = "tdlib")]
    Tdlib(tgrs_tdlib::client::Client),
    #[cfg(not(feature = "tdlib"))]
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
                let inner = tgrs_tdlib::client::Client::new(Arc::clone(&store), params);
                Ok(Self {
                    inner: ClientInner::Tdlib(inner),
                    store,
                })
            }
            other => Err(unavailable_error(other)),
        }
    }

    /// Capabilities of the active backend.
    pub fn capabilities(&self) -> BackendCapabilities {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            ClientInner::Tdlib(c) => c.capabilities(),
            #[cfg(not(feature = "tdlib"))]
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
            #[cfg(not(feature = "tdlib"))]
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
            #[cfg(not(feature = "tdlib"))]
            ClientInner::Unavailable(_) => false,
        }
    }

    /// Whether the local session/database is encrypted.
    pub fn is_database_encrypted(&self) -> bool {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            ClientInner::Tdlib(c) => c.is_database_encrypted(),
            #[cfg(not(feature = "tdlib"))]
            ClientInner::Unavailable(_) => false,
        }
    }

    /// Starts receiving updates into [`Store`] and forwarding notifications to `notify`.
    pub fn start(&mut self, notify: UnboundedSender<Notification>) {
        match &mut self.inner {
            #[cfg(feature = "tdlib")]
            ClientInner::Tdlib(c) => c.start(notify),
            #[cfg(not(feature = "tdlib"))]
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
            #[cfg(not(feature = "tdlib"))]
            ClientInner::Unavailable(_) => {}
        }
    }

    /// Configures per-client backend logging (TDLib log stream).
    pub async fn set_logging(&self, logging: &TdLogging) {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            ClientInner::Tdlib(c) => c.set_logging(logging).await,
            #[cfg(not(feature = "tdlib"))]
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
            #[cfg(not(feature = "tdlib"))]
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
            #[cfg(not(feature = "tdlib"))]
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
            #[cfg(not(feature = "tdlib"))]
            ClientInner::Unavailable(_) => {}
        }
    }

    /// Signs out of Telegram and destroys the local session.
    pub async fn log_out(&mut self) {
        match &mut self.inner {
            #[cfg(feature = "tdlib")]
            ClientInner::Tdlib(c) => c.log_out().await,
            #[cfg(not(feature = "tdlib"))]
            ClientInner::Unavailable(_) => {}
        }
    }

    /// Fetches the logged-in user into [`Store`].
    pub async fn get_me(&self) {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            ClientInner::Tdlib(c) => c.get_me().await,
            #[cfg(not(feature = "tdlib"))]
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
    #[cfg(not(feature = "tdlib"))]
    Unavailable(BackendKind),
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
            #[cfg(not(feature = "tdlib"))]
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
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(backend) => Files {
                inner: FilesInner::Unavailable(*backend),
            },
        }
    }

    /// Loads up to `limit` more chats of `chat_list`.
    pub async fn load_chats(&self, chat_list: TdChatList, limit: i32) -> bool {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.load_chats(chat_list, limit).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(_) => {
                let _ = (chat_list, limit);
                false
            }
        }
    }

    /// Marks the open chat's unread messages as read.
    pub async fn view_all_messages(&self) {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.view_all_messages().await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(_) => {}
        }
    }

    /// Mutes or unmutes a chat.
    pub async fn set_chat_muted(&self, chat_id: i64, muted: bool) -> Result<(), ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.set_chat_muted(chat_id, muted).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (chat_id, muted);
                Err(unavailable_error(*b))
            }
        }
    }

    /// Fetches notification settings for all scopes and optionally `chat_id`.
    pub async fn notification_settings(
        &self,
        chat_id: Option<i64>,
    ) -> Result<NotificationSettings, ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.notification_settings(chat_id).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = chat_id;
                Err(unavailable_error(*b))
            }
        }
    }

    /// Updates a scope or chat notification option.
    pub async fn set_notification_option(
        &self,
        target: NotificationTarget,
        option: NotificationOption,
        value: Option<bool>,
    ) -> Result<(), ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.set_notification_option(target, option, value).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (target, option, value);
                Err(unavailable_error(*b))
            }
        }
    }

    /// Fetches Telegram's server-side privacy settings.
    pub async fn privacy_settings(&self) -> Result<PrivacySettings, ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.privacy_settings().await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => Err(unavailable_error(*b)),
        }
    }

    /// Updates a server-side privacy setting.
    pub async fn set_privacy_rules(
        &self,
        setting: PrivacySetting,
        rules: &PrivacyRules,
    ) -> Result<(), ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.set_privacy_rules(setting, rules).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (setting, rules);
                Err(unavailable_error(*b))
            }
        }
    }

    /// Updates read-date privacy visibility.
    pub async fn set_show_read_date(&self, show: bool) -> Result<(), ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.set_show_read_date(show).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = show;
                Err(unavailable_error(*b))
            }
        }
    }

    /// Sends a typing indicator to `chat_id` (and optional forum topic).
    pub async fn send_typing(&self, chat_id: i64, topic: Option<MessageTopicRef>) {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.send_typing(chat_id, topic).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(_) => {
                let _ = (chat_id, topic);
            }
        }
    }

    /// Moves a chat to or from the Archive list.
    pub async fn set_chat_archived(&self, chat_id: i64, archived: bool) -> Result<(), ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.set_chat_archived(chat_id, archived).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (chat_id, archived);
                Err(unavailable_error(*b))
            }
        }
    }

    /// Pins or unpins a chat in its list.
    pub async fn set_chat_pinned(&self, chat_id: i64, pinned: bool) -> Result<(), ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.set_chat_pinned(chat_id, pinned).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (chat_id, pinned);
                Err(unavailable_error(*b))
            }
        }
    }

    /// Saves or clears a chat or topic draft.
    pub async fn set_draft(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        text: &str,
    ) -> Result<(), ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.set_draft(chat_id, topic_id, text).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (chat_id, topic_id, text);
                Err(unavailable_error(*b))
            }
        }
    }

    /// Reorders pinned chats in the Main or Archive list.
    pub async fn set_pinned_chats(
        &self,
        archived: bool,
        chat_ids: Vec<i64>,
    ) -> Result<(), ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.set_pinned_chats(archived, chat_ids).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (archived, chat_ids);
                Err(unavailable_error(*b))
            }
        }
    }

    /// Marks a chat read or unread.
    pub async fn set_chat_read(
        &self,
        chat_id: i64,
        read: bool,
        last_message_id: i64,
    ) -> Result<(), ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.set_chat_read(chat_id, read, last_message_id).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (chat_id, read, last_message_id);
                Err(unavailable_error(*b))
            }
        }
    }

    /// Leaves a group or channel.
    pub async fn leave_chat(&self, chat_id: i64) -> Result<(), ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.leave_chat(chat_id).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = chat_id;
                Err(unavailable_error(*b))
            }
        }
    }

    /// Deletes a chat.
    pub async fn delete_chat(&self, chat_id: i64) -> Result<(), ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.delete_chat(chat_id).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = chat_id;
                Err(unavailable_error(*b))
            }
        }
    }

    /// Clears a chat's message history.
    pub async fn clear_chat_history(
        &self,
        chat_id: i64,
        for_everyone: bool,
    ) -> Result<(), ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.clear_chat_history(chat_id, for_everyone).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (chat_id, for_everyone);
                Err(unavailable_error(*b))
            }
        }
    }

    /// Looks up a public chat by `@username`.
    pub async fn search_public_chat(&self, username: &str) -> Result<i64, ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.search_public_chat(username).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = username;
                Err(unavailable_error(*b))
            }
        }
    }

    /// Blocks or unblocks a sender.
    pub async fn set_sender_blocked(
        &self,
        sender: TdMessageSender,
        blocked: bool,
    ) -> Result<(), ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.set_sender_blocked(sender, blocked).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (sender, blocked);
                Err(unavailable_error(*b))
            }
        }
    }

    /// Blocks or unblocks a private chat peer.
    pub async fn set_chat_blocked(&self, chat_id: i64, blocked: bool) -> Result<(), ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.set_chat_blocked(chat_id, blocked).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (chat_id, blocked);
                Err(unavailable_error(*b))
            }
        }
    }

    /// Lists blocked senders.
    pub async fn blocked_senders(&self) -> Result<Vec<BlockedSender>, ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.blocked_senders().await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => Err(unavailable_error(*b)),
        }
    }

    /// Advances a report flow on a chat or messages.
    pub async fn report_chat(
        &self,
        chat_id: i64,
        option_id: &str,
        message_ids: Vec<i64>,
        text: &str,
    ) -> Result<ReportStep, ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.report_chat(chat_id, option_id, message_ids, text).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (chat_id, option_id, message_ids, text);
                Err(unavailable_error(*b))
            }
        }
    }

    /// Forwards messages to another chat.
    pub async fn forward_messages(
        &self,
        chat_id: i64,
        from_chat_id: i64,
        message_ids: Vec<i64>,
        send_copy: bool,
    ) -> Result<usize, ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => {
                r.forward_messages(chat_id, from_chat_id, message_ids, send_copy)
                    .await
            }
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (chat_id, from_chat_id, message_ids, send_copy);
                Err(unavailable_error(*b))
            }
        }
    }

    /// Lists active sessions.
    pub async fn active_sessions(&self) -> Result<Vec<SessionEntry>, ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.active_sessions().await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => Err(unavailable_error(*b)),
        }
    }

    /// Terminates one active session.
    pub async fn terminate_session(&self, session_id: i64) -> Result<(), ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.terminate_session(session_id).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = session_id;
                Err(unavailable_error(*b))
            }
        }
    }

    /// Terminates all other active sessions.
    pub async fn terminate_other_sessions(&self) -> Result<(), ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.terminate_other_sessions().await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => Err(unavailable_error(*b)),
        }
    }

    /// Fetches local cache / storage usage statistics.
    pub async fn storage_usage(&self) -> Result<StorageUsage, ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.storage_usage().await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => Err(unavailable_error(*b)),
        }
    }

    /// Clears cached files for `chat_id` or globally.
    pub async fn clear_cache(&self, chat_id: Option<i64>) -> Result<i64, ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.clear_cache(chat_id).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = chat_id;
                Err(unavailable_error(*b))
            }
        }
    }

    /// Trims cached files by maximum size and age.
    pub async fn trim_cache(&self, max_size: i64, max_age: i32) -> Result<i64, ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.trim_cache(max_size, max_age).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (max_size, max_age);
                Err(unavailable_error(*b))
            }
        }
    }

    /// Confirms an unconfirmed login session.
    pub async fn confirm_session(&self, session_id: i64) -> Result<(), ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.confirm_session(session_id).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = session_id;
                Err(unavailable_error(*b))
            }
        }
    }

    /// Applies one edit to the logged-in user's profile.
    pub async fn change_profile(&self, change: &ProfileChange) -> Result<(), ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.change_profile(change).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = change;
                Err(unavailable_error(*b))
            }
        }
    }

    /// Loads full profile info for `chat_id` into [`Store`].
    pub async fn load_profile(&self, chat_id: i64) -> Result<(), ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.load_profile(chat_id).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = chat_id;
                Err(unavailable_error(*b))
            }
        }
    }

    /// Fetches topics of a forum chat.
    pub async fn get_forum_topics(&self, chat_id: i64) -> Result<Vec<TopicEntry>, ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.get_forum_topics(chat_id).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = chat_id;
                Err(unavailable_error(*b))
            }
        }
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
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => {
                r.get_chat_history_batch(chat_id, topic_id, from_message_id, offset, limit)
                    .await
            }
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(_) => {
                let _ = (chat_id, topic_id, from_message_id, offset, limit);
                (Vec::new(), false)
            }
        }
    }

    /// Searches messages inside `chat_id` (or one of its topics).
    pub async fn search_chat_messages(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
        query: String,
        limit: i32,
    ) -> Result<Vec<MessageEntry>, ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.search_chat_messages(chat_id, topic, query, limit).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (chat_id, topic, query, limit);
                Err(unavailable_error(*b))
            }
        }
    }

    /// Searches messages globally across all chats.
    pub async fn search_global_messages(
        &self,
        query: String,
        limit: i32,
    ) -> Result<Vec<(i64, MessageEntry)>, ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.search_global_messages(query, limit).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (query, limit);
                Err(unavailable_error(*b))
            }
        }
    }

    /// Finds the next unread mention or reply in `chat_id`.
    pub async fn next_unread_mention(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
    ) -> Result<Option<MessageEntry>, ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.next_unread_mention(chat_id, topic).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (chat_id, topic);
                Err(unavailable_error(*b))
            }
        }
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
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => {
                r.search_shared_media(chat_id, topic, filter, from_message_id, limit)
                    .await
            }
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (chat_id, topic, filter, from_message_id, limit);
                Err(unavailable_error(*b))
            }
        }
    }

    /// Fetches all pinned messages in a chat or topic.
    pub async fn fetch_all_pinned_messages(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
    ) -> Vec<MessageEntry> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.fetch_all_pinned_messages(chat_id, topic).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(_) => {
                let _ = (chat_id, topic);
                Vec::new()
            }
        }
    }

    /// Queries an inline bot by username.
    pub async fn query_inline_bot(
        &self,
        chat_id: i64,
        bot_username: &str,
        query: &str,
        offset: &str,
    ) -> Result<InlineQueryResponse, ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => {
                r.query_inline_bot(chat_id, bot_username, query, offset)
                    .await
            }
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (chat_id, bot_username, query, offset);
                Err(unavailable_error(*b))
            }
        }
    }

    /// Sends a chosen inline query result.
    pub async fn send_inline_query_result(
        &self,
        to: Destination,
        query_id: i64,
        result_id: String,
    ) -> Result<MessageEntry, ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.send_inline_query_result(to, query_id, result_id).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (to, query_id, result_id);
                Err(unavailable_error(*b))
            }
        }
    }

    /// Sends a text message.
    pub async fn send_message(
        &self,
        to: Destination,
        message: String,
    ) -> Result<MessageEntry, ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.send_message(to, message).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (to, message);
                Err(unavailable_error(*b))
            }
        }
    }

    /// Sends local files with an optional caption.
    pub async fn send_files(
        &self,
        to: Destination,
        file_paths: Vec<String>,
        caption: String,
        send_as: SendAs,
    ) -> Result<(), ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.send_files(to, file_paths, caption, send_as).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (to, file_paths, caption, send_as);
                Err(unavailable_error(*b))
            }
        }
    }

    /// Sends a sticker.
    pub async fn send_sticker(
        &self,
        to: Destination,
        sticker: &StickerEntry,
    ) -> Result<MessageEntry, ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.send_sticker(to, sticker).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (to, sticker);
                Err(unavailable_error(*b))
            }
        }
    }

    /// Lists installed sticker sets (and recent stickers).
    pub async fn get_sticker_sets(&self) -> Result<Vec<StickerSetEntry>, ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.get_sticker_sets().await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => Err(unavailable_error(*b)),
        }
    }

    /// Loads one sticker set with its stickers.
    pub async fn get_sticker_set(&self, set_id: i64) -> Result<StickerSetEntry, ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.get_sticker_set(set_id).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = set_id;
                Err(unavailable_error(*b))
            }
        }
    }

    /// Edits a message's text or caption.
    pub async fn edit_message(&self, message_id: i64, message: String) -> Result<(), ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.edit_message(message_id, message).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (message_id, message);
                Err(unavailable_error(*b))
            }
        }
    }

    /// Deletes messages in `chat_id`.
    pub async fn delete_messages(&self, chat_id: i64, message_ids: Vec<i64>, revoke: bool) {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.delete_messages(chat_id, message_ids, revoke).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(_) => {
                let _ = (chat_id, message_ids, revoke);
            }
        }
    }

    /// Lists available emoji reactions for a message.
    pub async fn available_reactions(
        &self,
        chat_id: i64,
        message_id: i64,
    ) -> Result<Vec<String>, ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.available_reactions(chat_id, message_id).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (chat_id, message_id);
                Err(unavailable_error(*b))
            }
        }
    }

    /// Adds or removes a reaction on a message.
    pub async fn set_reaction(
        &self,
        chat_id: i64,
        message_id: i64,
        emoji: String,
        add: bool,
    ) -> Result<(), ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.set_reaction(chat_id, message_id, emoji, add).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (chat_id, message_id, emoji, add);
                Err(unavailable_error(*b))
            }
        }
    }

    /// Pins or unpins a message.
    pub async fn set_pinned(
        &self,
        chat_id: i64,
        message_id: i64,
        pinned: bool,
    ) -> Result<(), ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.set_pinned(chat_id, message_id, pinned).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (chat_id, message_id, pinned);
                Err(unavailable_error(*b))
            }
        }
    }

    /// Fetches a message's public HTTPS link.
    pub async fn message_link(&self, chat_id: i64, message_id: i64) -> Result<String, ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.message_link(chat_id, message_id).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (chat_id, message_id);
                Err(unavailable_error(*b))
            }
        }
    }

    /// Enables quick acks where supported.
    pub async fn use_quick_ack(&self) {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.use_quick_ack().await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(_) => {}
        }
    }

    /// Reports the user online.
    pub async fn online(&self) {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.online().await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(_) => {}
        }
    }

    /// Reports the user offline.
    pub async fn offline(&self) {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.offline().await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(_) => {}
        }
    }

    /// Disables animated emoji substitution where supported.
    pub async fn disable_animated_emoji(&self, disable: bool) {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.disable_animated_emoji(disable).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(_) => {
                let _ = disable;
            }
        }
    }

    /// Enables notification updates.
    pub async fn enable_notifications(&self) {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.enable_notifications().await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(_) => {}
        }
    }

    /// Fetches official Telegram sponsored messages for a public channel.
    #[cfg(feature = "sponsored-messages")]
    pub async fn get_chat_sponsored_messages(
        &self,
        chat_id: i64,
    ) -> Result<Vec<SponsoredMessage>, ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.get_chat_sponsored_messages(chat_id).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = chat_id;
                Err(unavailable_error(*b))
            }
        }
    }

    /// Reports that a sponsored message was viewed.
    #[cfg(feature = "sponsored-messages")]
    pub async fn view_sponsored_message(&self, chat_id: i64, message_id: i64) {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => r.view_sponsored_message(chat_id, message_id).await,
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(_) => {
                let _ = (chat_id, message_id);
            }
        }
    }

    /// Reports that a sponsored message was clicked.
    #[cfg(feature = "sponsored-messages")]
    pub async fn click_sponsored_message(
        &self,
        chat_id: i64,
        message_id: i64,
        is_media_click: bool,
    ) -> Result<(), ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            RequestsInner::Tdlib(r) => {
                r.click_sponsored_message(chat_id, message_id, is_media_click)
                    .await
            }
            #[cfg(not(feature = "tdlib"))]
            RequestsInner::Unavailable(b) => {
                let _ = (chat_id, message_id, is_media_click);
                Err(unavailable_error(*b))
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum FilesInner {
    #[cfg(feature = "tdlib")]
    Tdlib(tgrs_tdlib::client::Files),
    #[cfg(not(feature = "tdlib"))]
    Unavailable(BackendKind),
}

/// File transfer handle usable from background tasks.
#[derive(Debug, Clone, Copy)]
pub struct Files {
    inner: FilesInner,
}

impl Files {
    /// Pauses an active download, keeping partial data.
    pub async fn pause(&self, file_id: i32) -> Result<(), ClientError> {
        match &self.inner {
            #[cfg(feature = "tdlib")]
            FilesInner::Tdlib(f) => f.pause(file_id).await,
            #[cfg(not(feature = "tdlib"))]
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
            #[cfg(not(feature = "tdlib"))]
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
            #[cfg(not(feature = "tdlib"))]
            FilesInner::Unavailable(b) => {
                let _ = file_id;
                Err(unavailable_error(*b))
            }
        }
    }
}
