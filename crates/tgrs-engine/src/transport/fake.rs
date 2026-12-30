//! Deterministic in-memory Telegram server simulator implementing [`MtprotoTransport`].
//!
//! Used by `tgrs-engine` unit, integration, and replay tests to exercise every
//! auth flow (code, 2FA, QR, email, registration), messaging, drafts, topics,
//! stickers, privacy, sessions, profiles, notifications, sponsored messages,
//! expired file references, and offline/flood-wait failure injection.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};

use tokio::sync::Notify;

#[cfg(feature = "sponsored-messages")]
use tgrs_core::model::SponsoredMessage;
use tgrs_core::model::{
    BlockedSender, ChatRecord, ClientError, Destination, InlineQueryResponse, MediaCounts,
    MessageEntry, MessageTopicRef, NotificationOption, NotificationScope, NotificationSettings,
    NotificationTarget, PrivacyRules, PrivacySetting, PrivacySettings, ProfileChange, Reaction,
    ReportStep, ScopeSettings, SendAs, SessionEntry, SharedMediaFilter, StickerEntry,
    StickerSetEntry, TdChatList, TdMessageSender, TopicEntry, UserFullRecord, UserRecord,
};

use crate::db::UpdateState;
use crate::updates::EngineUpdate;

use super::{AuthChallenge, BoxFuture, FileChunk, LoadedProfile, MtprotoTransport};

/// Configurable auth requirements for [`FakeTransport`].
#[derive(Debug, Clone)]
pub struct FakeAuthPolicy {
    /// Expected verification code.
    pub expected_code: String,
    /// Require email address + email code before code login succeeds.
    pub require_email: bool,
    /// Expected email code when `require_email` is true.
    pub expected_email_code: String,
    /// Optional 2FA password required after code/QR confirmation.
    pub expected_password: Option<String>,
    /// Require new-user registration after code verification.
    pub require_registration: bool,
    /// Number of QR polls returning a refreshed link before confirmation.
    pub qr_polls_before_confirm: u32,
}

impl Default for FakeAuthPolicy {
    fn default() -> Self {
        Self {
            expected_code: "12345".into(),
            require_email: false,
            expected_email_code: "654321".into(),
            expected_password: None,
            require_registration: false,
            qr_polls_before_confirm: 0,
        }
    }
}

/// Shared mutable state inside [`FakeTransport`].
#[derive(Debug)]
pub struct FakeServerState {
    /// Logged-in user profile.
    pub me: UserRecord,
    /// User bio/full info.
    pub user_fulls: HashMap<i64, UserFullRecord>,
    /// Auth policy.
    pub auth_policy: FakeAuthPolicy,
    /// Valid raw auth key bytes accepted for session resume.
    pub valid_auth_key: Vec<u8>,
    /// Current QR poll counter.
    pub qr_polls: u32,
    /// Whether the simulated network is currently offline.
    pub offline: bool,
    /// Optional one-shot error to return on next `send_message`.
    pub next_send_error: Option<ClientError>,
    /// Chats keyed by chat id.
    pub chats: HashMap<i64, ChatRecord>,
    /// Users keyed by user id.
    pub users: HashMap<i64, UserRecord>,
    /// Messages keyed by chat id.
    pub messages: HashMap<i64, Vec<MessageEntry>>,
    /// Forum topics keyed by chat id.
    pub topics: HashMap<i64, Vec<TopicEntry>>,
    /// Sticker sets.
    pub sticker_sets: Vec<StickerSetEntry>,
    /// Active sessions.
    pub sessions: Vec<SessionEntry>,
    /// Blocked senders.
    pub blocked: Vec<BlockedSender>,
    /// Privacy settings.
    pub privacy: PrivacySettings,
    /// Notification settings.
    pub notifications: NotificationSettings,
    /// Sponsored messages per channel id.
    #[cfg(feature = "sponsored-messages")]
    pub sponsored: HashMap<i64, Vec<SponsoredMessage>>,
    /// Recorded sponsored views `(chat_id, message_id)`.
    #[cfg(feature = "sponsored-messages")]
    pub sponsored_views: Vec<(i64, i64)>,
    /// Recorded sponsored clicks `(chat_id, message_id, is_media)`.
    #[cfg(feature = "sponsored-messages")]
    pub sponsored_clicks: Vec<(i64, i64, bool)>,
    /// Files available for chunked download (`file_id -> bytes`).
    pub files: HashMap<i32, Vec<u8>>,
    /// File IDs whose next chunk download fails with `FILE_REFERENCE_EXPIRED`
    /// until `refresh_file_reference` is called.
    pub expired_file_refs: HashSet<i32>,
    /// Count of `refresh_file_reference` calls per file id.
    pub file_ref_refreshes: HashMap<i32, u32>,
    /// Queued difference updates returned by `get_difference`.
    pub pending_difference: (UpdateState, Vec<EngineUpdate>),
    /// What `next_updates` returns, in order; then it waits for more.
    pub live_updates: VecDeque<Result<Vec<EngineUpdate>, ClientError>>,
    /// Count of `confirm_updates` calls.
    pub confirmed_updates: usize,
    /// Online/offline calls recorded.
    pub online_history: Vec<bool>,
    /// Typing calls recorded `(chat_id, topic)`.
    pub typing_calls: Vec<(i64, Option<MessageTopicRef>)>,
    /// Saved drafts `(chat_id, topic_id) -> text`.
    pub drafts: HashMap<(i64, Option<i32>), String>,
    /// Monotonic server message id generator.
    pub next_message_id: i64,
}

impl Default for FakeServerState {
    fn default() -> Self {
        let me = UserRecord {
            id: 1,
            first_name: "Demo".into(),
            last_name: "User".into(),
            active_usernames: vec!["demo_user".into()],
            editable_username: "demo_user".into(),
            phone_number: "+10000000001".into(),
            ..UserRecord::default()
        };
        let mut users = HashMap::new();
        users.insert(me.id, me.clone());
        Self {
            me,
            user_fulls: HashMap::new(),
            auth_policy: FakeAuthPolicy::default(),
            valid_auth_key: vec![0x42u8; 256],
            qr_polls: 0,
            offline: false,
            next_send_error: None,
            chats: HashMap::new(),
            users,
            messages: HashMap::new(),
            topics: HashMap::new(),
            sticker_sets: Vec::new(),
            sessions: vec![SessionEntry {
                id: 1,
                is_current: true,
                application: "tgrs 0.3".into(),
                device: "Linux".into(),
                last_active: "online".into(),
                ..SessionEntry::default()
            }],
            blocked: Vec::new(),
            privacy: PrivacySettings {
                rules: PrivacySetting::ALL
                    .iter()
                    .map(|&s| (s, PrivacyRules::default()))
                    .collect(),
                show_read_date: true,
            },
            notifications: NotificationSettings {
                scopes: NotificationScope::ALL
                    .iter()
                    .map(|&scope| ScopeSettings {
                        scope,
                        alerts: true,
                        preview: true,
                        mentions: true,
                        pinned_messages: true,
                    })
                    .collect(),
                chat: None,
            },
            #[cfg(feature = "sponsored-messages")]
            sponsored: HashMap::new(),
            #[cfg(feature = "sponsored-messages")]
            sponsored_views: Vec::new(),
            #[cfg(feature = "sponsored-messages")]
            sponsored_clicks: Vec::new(),
            files: HashMap::new(),
            expired_file_refs: HashSet::new(),
            file_ref_refreshes: HashMap::new(),
            pending_difference: (UpdateState::default(), Vec::new()),
            live_updates: VecDeque::new(),
            confirmed_updates: 0,
            online_history: Vec::new(),
            typing_calls: Vec::new(),
            drafts: HashMap::new(),
            next_message_id: 1000,
        }
    }
}

/// Deterministic in-memory transport backed by [`FakeServerState`].
#[derive(Debug, Clone, Default)]
pub struct FakeTransport {
    state: Arc<Mutex<FakeServerState>>,
    updates_arrived: Arc<Notify>,
    updates_confirmed: Arc<Notify>,
}

impl FakeTransport {
    /// Lets `next_updates` return `updates`.
    pub fn push_updates(&self, updates: Result<Vec<EngineUpdate>, ClientError>) {
        self.state.lock().unwrap().live_updates.push_back(updates);
        self.updates_arrived.notify_one();
    }

    /// Waits until `confirm_updates` was called `count` times.
    pub async fn wait_for_confirmed(&self, count: usize) {
        while self.state.lock().unwrap().confirmed_updates < count {
            self.updates_confirmed.notified().await;
        }
    }

    /// Creates a new fake transport with default state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Locks the underlying simulated server state for test setup and assertions.
    pub fn state(&self) -> std::sync::MutexGuard<'_, FakeServerState> {
        self.state.lock().unwrap()
    }

    fn check_online(state: &FakeServerState) -> Result<(), ClientError> {
        if state.offline {
            Err(ClientError::new(503, "NETWORK_OFFLINE"))
        } else {
            Ok(())
        }
    }

    fn authorized_challenge(state: &FakeServerState) -> AuthChallenge {
        AuthChallenge::Authorized {
            user: state.me.clone(),
            dc_id: 2,
            auth_key: zeroize::Zeroizing::new(state.valid_auth_key.clone()),
        }
    }
}

impl MtprotoTransport for FakeTransport {
    fn auth_state<'a>(
        &'a self,
        _dc_id: i32,
        existing_key: Option<&'a [u8]>,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            if existing_key.is_some_and(|k| k == state.valid_auth_key.as_slice()) {
                Self::authorized_challenge(&state)
            } else {
                AuthChallenge::NeedLogin
            }
        });
        Box::pin(async move { res })
    }

    fn request_login_code<'a>(
        &'a self,
        phone_number: &'a str,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state).and_then(|()| {
            if phone_number.trim().is_empty() {
                return Err(ClientError::new(400, "PHONE_NUMBER_INVALID"));
            }
            if state.auth_policy.require_email {
                Ok(AuthChallenge::NeedEmailAddress)
            } else {
                Ok(AuthChallenge::NeedCode)
            }
        });
        Box::pin(async move { res })
    }

    fn submit_login_code<'a>(
        &'a self,
        code: &'a str,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state).and_then(|()| {
            if code.trim() != state.auth_policy.expected_code {
                return Err(ClientError::new(400, "PHONE_CODE_INVALID"));
            }
            if state.auth_policy.expected_password.is_some() {
                Ok(AuthChallenge::NeedPassword)
            } else if state.auth_policy.require_registration {
                Ok(AuthChallenge::NeedRegistration)
            } else {
                Ok(Self::authorized_challenge(&state))
            }
        });
        Box::pin(async move { res })
    }

    fn submit_email_address<'a>(
        &'a self,
        email: &'a str,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state).and_then(|()| {
            if !email.contains('@') {
                return Err(ClientError::new(400, "EMAIL_INVALID"));
            }
            Ok(AuthChallenge::NeedEmailCode)
        });
        Box::pin(async move { res })
    }

    fn submit_email_code<'a>(
        &'a self,
        code: &'a str,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state).and_then(|()| {
            if code.trim() != state.auth_policy.expected_email_code {
                return Err(ClientError::new(400, "CODE_INVALID"));
            }
            Ok(AuthChallenge::NeedCode)
        });
        Box::pin(async move { res })
    }

    fn submit_password<'a>(
        &'a self,
        password: &'a str,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state).and_then(|()| {
            if state.auth_policy.expected_password.as_deref() != Some(password) {
                return Err(ClientError::new(400, "PASSWORD_HASH_INVALID"));
            }
            Ok(Self::authorized_challenge(&state))
        });
        Box::pin(async move { res })
    }

    fn submit_registration<'a>(
        &'a self,
        first_name: &'a str,
        last_name: &'a str,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).and_then(|()| {
            if first_name.trim().is_empty() {
                return Err(ClientError::new(400, "FIRSTNAME_INVALID"));
            }
            state.me.first_name = first_name.to_owned();
            state.me.last_name = last_name.to_owned();
            Ok(Self::authorized_challenge(&state))
        });
        Box::pin(async move { res })
    }

    fn request_qr_login(&self) -> BoxFuture<'_, Result<AuthChallenge, ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            state.qr_polls = 0;
            AuthChallenge::WaitQrConfirmation {
                link: "tg://login?token=fake-token-0".into(),
            }
        });
        Box::pin(async move { res })
    }

    fn poll_qr_login(&self) -> BoxFuture<'_, Result<AuthChallenge, ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            if state.qr_polls < state.auth_policy.qr_polls_before_confirm {
                state.qr_polls += 1;
                AuthChallenge::WaitQrConfirmation {
                    link: format!("tg://login?token=fake-token-{}", state.qr_polls),
                }
            } else if state.auth_policy.expected_password.is_some() {
                AuthChallenge::NeedPassword
            } else {
                Self::authorized_challenge(&state)
            }
        });
        Box::pin(async move { res })
    }

    fn log_out(&self) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Ok(()) })
    }

    fn get_me(&self) -> BoxFuture<'_, Result<UserRecord, ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| state.me.clone());
        Box::pin(async move { res })
    }

    fn get_dialogs(
        &self,
        chat_list: TdChatList,
        limit: i32,
    ) -> BoxFuture<'_, Result<super::DialogsBatch, ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            let chats: Vec<ChatRecord> = state
                .chats
                .values()
                .filter(|c| c.positions.iter().any(|p| p.list == chat_list))
                .take(limit.max(0) as usize)
                .cloned()
                .collect();
            let users: Vec<UserRecord> = state.users.values().cloned().collect();
            (chats, users)
        });
        Box::pin(async move { res })
    }

    fn get_history(
        &self,
        chat_id: i64,
        _topic_id: Option<i32>,
        from_message_id: i64,
        _offset: i32,
        limit: i32,
    ) -> BoxFuture<'_, Result<Vec<MessageEntry>, ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            let mut msgs: Vec<MessageEntry> = state
                .messages
                .get(&chat_id)
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .filter(|m| from_message_id <= 0 || m.id() < from_message_id)
                .collect();
            msgs.sort_by_key(MessageEntry::id);
            let keep = limit.max(0) as usize;
            if msgs.len() > keep {
                msgs.split_off(msgs.len() - keep)
            } else {
                msgs
            }
        });
        Box::pin(async move { res })
    }

    fn get_difference(
        &self,
        _state: UpdateState,
    ) -> BoxFuture<'_, Result<(UpdateState, Vec<EngineUpdate>), ClientError>> {
        let mut s = self.state.lock().unwrap();
        let res = Self::check_online(&s).map(|()| std::mem::take(&mut s.pending_difference));
        Box::pin(async move { res })
    }

    fn next_updates(&self) -> BoxFuture<'_, Result<Vec<EngineUpdate>, ClientError>> {
        Box::pin(async move {
            loop {
                let next = self.state.lock().unwrap().live_updates.pop_front();
                if let Some(updates) = next {
                    return updates;
                }
                self.updates_arrived.notified().await;
            }
        })
    }

    fn confirm_updates(&self) -> BoxFuture<'_, Result<(), ClientError>> {
        self.state.lock().unwrap().confirmed_updates += 1;
        self.updates_confirmed.notify_one();
        Box::pin(async { Ok(()) })
    }

    fn mark_read(
        &self,
        chat_id: i64,
        max_message_id: i64,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            if let Some(chat) = state.chats.get_mut(&chat_id) {
                chat.last_read_inbox_message_id =
                    chat.last_read_inbox_message_id.max(max_message_id);
                chat.unread_count = 0;
            }
        });
        Box::pin(async move { res })
    }

    fn set_online(&self, online: bool) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| state.online_history.push(online));
        Box::pin(async move { res })
    }

    fn send_typing(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| state.typing_calls.push((chat_id, topic)));
        Box::pin(async move { res })
    }

    fn send_message(
        &self,
        to: Destination,
        text: String,
    ) -> BoxFuture<'_, Result<MessageEntry, ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).and_then(|()| {
            if let Some(err) = state.next_send_error.take() {
                return Err(err);
            }
            state.next_message_id += 1;
            let id = state.next_message_id;
            let me_id = state.me.id;
            let mut entry =
                MessageEntry::plain(id, TdMessageSender::User(me_id), &text, 1_700_000_000);
            if let Some(reply_id) = to.reply_to {
                entry.set_reply_to(Some(tgrs_core::model::TdMessageReplyTo::Message(
                    tgrs_core::model::TdMessageReplyToMessage {
                        chat_id: to.chat_id,
                        message_id: reply_id,
                        quote: to.reply_quote.as_ref().map(|q| q.text.clone()),
                    },
                )));
            }
            state
                .messages
                .entry(to.chat_id)
                .or_default()
                .push(entry.clone());
            Ok(entry)
        });
        Box::pin(async move { res })
    }

    fn send_files(
        &self,
        to: Destination,
        file_paths: Vec<String>,
        caption: String,
        _send_as: SendAs,
    ) -> BoxFuture<'_, Result<Vec<MessageEntry>, ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            let mut sent = Vec::new();
            for (idx, path) in file_paths.into_iter().enumerate() {
                state.next_message_id += 1;
                let id = state.next_message_id;
                let text = if idx == 0 && !caption.is_empty() {
                    format!("{path}\n{caption}")
                } else {
                    path
                };
                let entry = MessageEntry::plain(
                    id,
                    TdMessageSender::User(state.me.id),
                    &text,
                    1_700_000_000,
                );
                state
                    .messages
                    .entry(to.chat_id)
                    .or_default()
                    .push(entry.clone());
                sent.push(entry);
            }
            sent
        });
        Box::pin(async move { res })
    }

    fn send_sticker(
        &self,
        to: Destination,
        sticker: StickerEntry,
    ) -> BoxFuture<'_, Result<MessageEntry, ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            state.next_message_id += 1;
            let id = state.next_message_id;
            let entry = MessageEntry::plain(
                id,
                TdMessageSender::User(state.me.id),
                &sticker.emoji,
                1_700_000_000,
            );
            state
                .messages
                .entry(to.chat_id)
                .or_default()
                .push(entry.clone());
            entry
        });
        Box::pin(async move { res })
    }

    fn edit_message(
        &self,
        chat_id: i64,
        message_id: i64,
        text: String,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            if let Some(list) = state.messages.get_mut(&chat_id)
                && let Some(msg) = list.iter_mut().find(|m| m.id() == message_id)
            {
                msg.set_parsed_content(
                    vec![vec![tgrs_core::model::TextSpan::plain(text)]],
                    tgrs_core::model::MessageContentType::Text,
                    None,
                );
                msg.set_is_edited(true);
            }
        });
        Box::pin(async move { res })
    }

    fn edit_message_media(
        &self,
        chat_id: i64,
        message_id: i64,
        path: String,
        _send_as: SendAs,
        caption: String,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            if let Some(list) = state.messages.get_mut(&chat_id)
                && let Some(msg) = list.iter_mut().find(|m| m.id() == message_id)
            {
                let summary = if caption.is_empty() {
                    path
                } else {
                    format!("{path}\n{caption}")
                };
                msg.set_parsed_content(
                    vec![vec![tgrs_core::model::TextSpan::plain(summary)]],
                    msg.content_type().clone(),
                    None,
                );
                msg.set_is_edited(true);
            }
        });
        Box::pin(async move { res })
    }

    fn delete_messages(
        &self,
        chat_id: i64,
        message_ids: Vec<i64>,
        _revoke: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            if let Some(list) = state.messages.get_mut(&chat_id) {
                list.retain(|m| !message_ids.contains(&m.id()));
            }
        });
        Box::pin(async move { res })
    }

    fn forward_messages(
        &self,
        chat_id: i64,
        from_chat_id: i64,
        message_ids: Vec<i64>,
        options: tgrs_core::model::ForwardOptions,
    ) -> BoxFuture<'_, Result<usize, ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            let sources: Vec<MessageEntry> = state
                .messages
                .get(&from_chat_id)
                .map(|l| {
                    l.iter()
                        .filter(|m| message_ids.contains(&m.id()))
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();
            let forwarded = sources.len();
            for src in sources {
                state.next_message_id += 1;
                let text = if options.drop_captions && src.media().is_some() {
                    String::new()
                } else {
                    src.message_content_to_string()
                };
                let entry = MessageEntry::plain(
                    state.next_message_id,
                    TdMessageSender::User(state.me.id),
                    &text,
                    1_700_000_000,
                );
                state.messages.entry(chat_id).or_default().push(entry);
            }
            if let Some(comment) = options.comment.filter(|c| !c.trim().is_empty()) {
                state.next_message_id += 1;
                let entry = MessageEntry::plain(
                    state.next_message_id,
                    TdMessageSender::User(state.me.id),
                    &comment,
                    1_700_000_000,
                );
                state.messages.entry(chat_id).or_default().push(entry);
            }
            // Matches TDLib's contract: returns how many requested messages could not be forwarded.
            message_ids.len().saturating_sub(forwarded)
        });
        Box::pin(async move { res })
    }

    fn set_pinned(
        &self,
        chat_id: i64,
        message_id: i64,
        pinned: bool,
        _options: tgrs_core::model::PinOptions,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            if let Some(list) = state.messages.get_mut(&chat_id)
                && let Some(msg) = list.iter_mut().find(|m| m.id() == message_id)
            {
                msg.set_is_pinned(pinned);
            }
        });
        Box::pin(async move { res })
    }

    fn fetch_pinned(
        &self,
        chat_id: i64,
        _topic: Option<MessageTopicRef>,
    ) -> BoxFuture<'_, Result<Vec<MessageEntry>, ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            let mut pins: Vec<MessageEntry> = state
                .messages
                .get(&chat_id)
                .map(|l| l.iter().filter(|m| m.is_pinned()).cloned().collect())
                .unwrap_or_default();
            pins.sort_by_key(|m| std::cmp::Reverse(m.id()));
            pins
        });
        Box::pin(async move { res })
    }

    fn available_reactions(
        &self,
        _chat_id: i64,
        _message_id: i64,
    ) -> BoxFuture<'_, Result<Vec<String>, ClientError>> {
        Box::pin(async { Ok(vec!["👍".into(), "❤️".into(), "🔥".into()]) })
    }

    fn set_reaction(
        &self,
        chat_id: i64,
        message_id: i64,
        emoji: String,
        add: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            if let Some(list) = state.messages.get_mut(&chat_id)
                && let Some(msg) = list.iter_mut().find(|m| m.id() == message_id)
            {
                let mut reactions = msg.reactions().to_vec();
                reactions.retain(|r| r.emoji != emoji);
                if add {
                    reactions.push(Reaction {
                        emoji,
                        count: 1,
                        chosen: true,
                    });
                }
                msg.set_reactions(reactions);
            }
        });
        Box::pin(async move { res })
    }

    fn message_link(
        &self,
        chat_id: i64,
        message_id: i64,
    ) -> BoxFuture<'_, Result<String, ClientError>> {
        Box::pin(async move { Ok(format!("https://t.me/c/{}/{}", chat_id.abs(), message_id)) })
    }

    fn set_draft(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        text: String,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            state.drafts.insert((chat_id, topic_id), text.clone());
            if topic_id.is_none()
                && let Some(chat) = state.chats.get_mut(&chat_id)
            {
                chat.draft = text;
            }
        });
        Box::pin(async move { res })
    }

    fn set_chat_archived(
        &self,
        chat_id: i64,
        archived: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            if let Some(chat) = state.chats.get_mut(&chat_id) {
                let target = if archived {
                    TdChatList::Archive
                } else {
                    TdChatList::Main
                };
                for pos in &mut chat.positions {
                    pos.list = target;
                }
            }
        });
        Box::pin(async move { res })
    }

    fn set_chat_pinned(
        &self,
        chat_id: i64,
        pinned: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            if let Some(chat) = state.chats.get_mut(&chat_id) {
                for pos in &mut chat.positions {
                    pos.is_pinned = pinned;
                }
            }
        });
        Box::pin(async move { res })
    }

    fn set_pinned_chats(
        &self,
        _archived: bool,
        _chat_ids: Vec<i64>,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async { Ok(()) })
    }

    fn set_chat_unread_mark(
        &self,
        chat_id: i64,
        unread: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            if let Some(chat) = state.chats.get_mut(&chat_id) {
                chat.is_marked_as_unread = unread;
            }
        });
        Box::pin(async move { res })
    }

    fn leave_chat(&self, chat_id: i64) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            state.chats.remove(&chat_id);
        });
        Box::pin(async move { res })
    }

    fn delete_chat(&self, chat_id: i64) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            state.chats.remove(&chat_id);
            state.messages.remove(&chat_id);
        });
        Box::pin(async move { res })
    }

    fn clear_chat_history(
        &self,
        chat_id: i64,
        _for_everyone: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            state.messages.remove(&chat_id);
        });
        Box::pin(async move { res })
    }

    fn search_public_chat<'a>(
        &'a self,
        username: &'a str,
    ) -> BoxFuture<'a, Result<ChatRecord, ClientError>> {
        let state = self.state.lock().unwrap();
        let needle = username.trim_start_matches('@').to_lowercase();
        let res = Self::check_online(&state).and_then(|()| {
            state
                .chats
                .values()
                .find(|c| c.title.to_lowercase() == needle)
                .cloned()
                .ok_or_else(|| ClientError::new(400, "USERNAME_NOT_OCCUPIED"))
        });
        Box::pin(async move { res })
    }

    fn get_forum_topics(
        &self,
        chat_id: i64,
    ) -> BoxFuture<'_, Result<Vec<TopicEntry>, ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state)
            .map(|()| state.topics.get(&chat_id).cloned().unwrap_or_default());
        Box::pin(async move { res })
    }

    fn search_chat_messages(
        &self,
        chat_id: i64,
        _topic: Option<MessageTopicRef>,
        query: String,
        filter: tgrs_core::model::ChatSearchFilter,
        limit: i32,
    ) -> BoxFuture<'_, Result<Vec<MessageEntry>, ClientError>> {
        let state = self.state.lock().unwrap();
        let needle = query.to_lowercase();
        let res = Self::check_online(&state).map(|()| {
            state
                .messages
                .get(&chat_id)
                .map(|l| {
                    l.iter()
                        .filter(|m| {
                            filter.matches(m)
                                && (needle.is_empty()
                                    || m.message_content_to_string()
                                        .to_lowercase()
                                        .contains(&needle))
                        })
                        .take(limit.max(0) as usize)
                        .cloned()
                        .collect()
                })
                .unwrap_or_default()
        });
        Box::pin(async move { res })
    }

    fn search_global_messages(
        &self,
        query: String,
        limit: i32,
    ) -> BoxFuture<'_, Result<Vec<(i64, MessageEntry)>, ClientError>> {
        let state = self.state.lock().unwrap();
        let needle = query.to_lowercase();
        let res = Self::check_online(&state).map(|()| {
            let mut out = Vec::new();
            for (&cid, list) in &state.messages {
                for m in list {
                    if m.message_content_to_string()
                        .to_lowercase()
                        .contains(&needle)
                    {
                        out.push((cid, m.clone()));
                        if out.len() >= limit.max(0) as usize {
                            return out;
                        }
                    }
                }
            }
            out
        });
        Box::pin(async move { res })
    }

    fn next_unread_mention(
        &self,
        _chat_id: i64,
        _topic: Option<MessageTopicRef>,
    ) -> BoxFuture<'_, Result<Option<MessageEntry>, ClientError>> {
        Box::pin(async { Ok(None) })
    }

    fn next_unread_reaction(
        &self,
        chat_id: i64,
        _topic: Option<MessageTopicRef>,
    ) -> BoxFuture<'_, Result<Option<MessageEntry>, ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            state
                .messages
                .get(&chat_id)
                .and_then(|l| l.iter().find(|m| !m.reactions().is_empty()).cloned())
        });
        Box::pin(async move { res })
    }

    fn search_shared_media(
        &self,
        chat_id: i64,
        _topic: Option<MessageTopicRef>,
        _filter: SharedMediaFilter,
        from_message_id: i64,
        limit: i32,
    ) -> BoxFuture<'_, Result<Vec<MessageEntry>, ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            state
                .messages
                .get(&chat_id)
                .map(|l| {
                    l.iter()
                        .filter(|m| {
                            m.media().is_some()
                                && (from_message_id <= 0 || m.id() < from_message_id)
                        })
                        .take(limit.max(0) as usize)
                        .cloned()
                        .collect()
                })
                .unwrap_or_default()
        });
        Box::pin(async move { res })
    }

    fn count_shared_media(
        &self,
        chat_id: i64,
        _topic: Option<MessageTopicRef>,
    ) -> BoxFuture<'_, Result<MediaCounts, ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            let messages = state.messages.get(&chat_id).into_iter().flatten();
            let of = |filter: SharedMediaFilter| {
                let count = messages.clone().filter(|m| filter.takes(m)).count();
                (filter, count as i32)
            };
            SharedMediaFilter::ALL.map(of).to_vec()
        });
        Box::pin(async move { res })
    }

    fn query_inline_bot<'a>(
        &'a self,
        _chat_id: i64,
        bot_username: &'a str,
        query: &'a str,
        _offset: &'a str,
    ) -> BoxFuture<'a, Result<InlineQueryResponse, ClientError>> {
        let resp = InlineQueryResponse {
            query_id: 1,
            bot_username: bot_username.to_owned(),
            query: query.to_owned(),
            results: Vec::new(),
            next_offset: String::new(),
        };
        Box::pin(async move { Ok(resp) })
    }

    fn send_inline_query_result(
        &self,
        to: Destination,
        _query_id: i64,
        result_id: String,
    ) -> BoxFuture<'_, Result<MessageEntry, ClientError>> {
        self.send_message(to, format!("[inline:{result_id}]"))
    }

    fn get_sticker_sets(&self) -> BoxFuture<'_, Result<Vec<StickerSetEntry>, ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| state.sticker_sets.clone());
        Box::pin(async move { res })
    }

    fn get_sticker_set(&self, set_id: i64) -> BoxFuture<'_, Result<StickerSetEntry, ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state).and_then(|()| {
            state
                .sticker_sets
                .iter()
                .find(|s| s.id == set_id)
                .cloned()
                .ok_or_else(|| ClientError::new(400, "STICKERSET_INVALID"))
        });
        Box::pin(async move { res })
    }

    fn set_chat_muted(&self, chat_id: i64, muted: bool) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            if let Some(chat) = state.chats.get_mut(&chat_id) {
                chat.is_muted = muted;
            }
        });
        Box::pin(async move { res })
    }

    fn notification_settings(
        &self,
        _chat_id: Option<i64>,
    ) -> BoxFuture<'_, Result<NotificationSettings, ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| state.notifications.clone());
        Box::pin(async move { res })
    }

    fn set_notification_option(
        &self,
        target: NotificationTarget,
        option: NotificationOption,
        value: Option<bool>,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            if let NotificationTarget::Scope(scope) = target
                && let Some(on) = value
                && let Some(entry) = state
                    .notifications
                    .scopes
                    .iter_mut()
                    .find(|s| s.scope == scope)
            {
                entry.set(option, on);
            }
        });
        Box::pin(async move { res })
    }

    fn privacy_settings(&self) -> BoxFuture<'_, Result<PrivacySettings, ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| state.privacy.clone());
        Box::pin(async move { res })
    }

    fn set_privacy_rules(
        &self,
        setting: PrivacySetting,
        rules: PrivacyRules,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            if let Some(slot) = state.privacy.rules_mut(setting) {
                *slot = rules;
            }
        });
        Box::pin(async move { res })
    }

    fn set_show_read_date(&self, show: bool) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| state.privacy.show_read_date = show);
        Box::pin(async move { res })
    }

    fn set_sender_blocked(
        &self,
        sender: TdMessageSender,
        blocked: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            state.blocked.retain(|b| b.sender != sender);
            if blocked {
                state.blocked.push(BlockedSender {
                    sender,
                    name: format!("{sender:?}"),
                });
            }
        });
        Box::pin(async move { res })
    }

    fn blocked_senders(&self) -> BoxFuture<'_, Result<Vec<BlockedSender>, ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| state.blocked.clone());
        Box::pin(async move { res })
    }

    fn report_chat<'a>(
        &'a self,
        _chat_id: i64,
        _option_id: &'a str,
        _message_ids: Vec<i64>,
        _text: &'a str,
    ) -> BoxFuture<'a, Result<ReportStep, ClientError>> {
        Box::pin(async { Ok(ReportStep::Done) })
    }

    fn active_sessions(&self) -> BoxFuture<'_, Result<Vec<SessionEntry>, ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| state.sessions.clone());
        Box::pin(async move { res })
    }

    fn terminate_session(&self, session_id: i64) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            state.sessions.retain(|s| s.id != session_id);
        });
        Box::pin(async move { res })
    }

    fn terminate_other_sessions(&self) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            state.sessions.retain(|s| s.is_current);
        });
        Box::pin(async move { res })
    }

    fn confirm_session(&self, session_id: i64) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            if let Some(s) = state.sessions.iter_mut().find(|s| s.id == session_id) {
                s.is_unconfirmed = false;
            }
        });
        Box::pin(async move { res })
    }

    fn change_profile(&self, change: ProfileChange) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| match change {
            ProfileChange::Name {
                first_name,
                last_name,
            } => {
                state.me.first_name = first_name;
                state.me.last_name = last_name;
                let me = state.me.clone();
                state.users.insert(me.id, me);
            }
            ProfileChange::Bio(bio) => {
                let me_id = state.me.id;
                state.user_fulls.entry(me_id).or_default().bio = bio;
            }
            ProfileChange::Username(username) => {
                state.me.editable_username = username.clone();
                state.me.active_usernames = if username.is_empty() {
                    Vec::new()
                } else {
                    vec![username]
                };
                let me = state.me.clone();
                state.users.insert(me.id, me);
            }
        });
        Box::pin(async move { res })
    }

    fn load_profile(&self, chat_id: i64) -> BoxFuture<'_, Result<LoadedProfile, ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| LoadedProfile {
            user: state.users.get(&chat_id).cloned(),
            user_full: state
                .user_fulls
                .get(&chat_id)
                .cloned()
                .map(|f| (chat_id, f)),
            ..LoadedProfile::default()
        });
        Box::pin(async move { res })
    }

    #[cfg(feature = "sponsored-messages")]
    fn get_sponsored_messages(
        &self,
        chat_id: i64,
    ) -> BoxFuture<'_, Result<Vec<SponsoredMessage>, ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state)
            .map(|()| state.sponsored.get(&chat_id).cloned().unwrap_or_default());
        Box::pin(async move { res })
    }

    #[cfg(feature = "sponsored-messages")]
    fn view_sponsored_message(
        &self,
        chat_id: i64,
        message_id: i64,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res =
            Self::check_online(&state).map(|()| state.sponsored_views.push((chat_id, message_id)));
        Box::pin(async move { res })
    }

    #[cfg(feature = "sponsored-messages")]
    fn click_sponsored_message(
        &self,
        chat_id: i64,
        message_id: i64,
        is_media_click: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            state
                .sponsored_clicks
                .push((chat_id, message_id, is_media_click))
        });
        Box::pin(async move { res })
    }

    #[cfg(feature = "timed-ttl")]
    fn mute_chat_for(
        &self,
        chat_id: i64,
        duration_secs: i32,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            if let Some(chat) = state.chats.get_mut(&chat_id) {
                chat.is_muted = duration_secs > 0;
            }
        });
        Box::pin(async move { res })
    }

    #[cfg(feature = "timed-ttl")]
    fn set_chat_auto_delete_time(
        &self,
        _chat_id: i64,
        _ttl_secs: i32,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state);
        Box::pin(async move { res })
    }

    #[cfg(feature = "timed-ttl")]
    fn get_default_auto_delete_time(&self) -> BoxFuture<'_, Result<i32, ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| 0);
        Box::pin(async move { res })
    }

    #[cfg(feature = "timed-ttl")]
    fn set_default_auto_delete_time(
        &self,
        _ttl_secs: i32,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state);
        Box::pin(async move { res })
    }

    #[cfg(feature = "timed-ttl")]
    fn get_account_ttl_days(&self) -> BoxFuture<'_, Result<i32, ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| 180);
        Box::pin(async move { res })
    }

    #[cfg(feature = "timed-ttl")]
    fn set_account_ttl_days(&self, _days: i32) -> BoxFuture<'_, Result<(), ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state);
        Box::pin(async move { res })
    }

    #[cfg(feature = "timed-ttl")]
    fn get_message_read_participants(
        &self,
        _chat_id: i64,
        _message_id: i64,
    ) -> BoxFuture<'_, Result<Vec<tgrs_core::model::ReadParticipant>, ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| Vec::new());
        Box::pin(async move { res })
    }

    #[cfg(feature = "contacts")]
    fn get_contacts(
        &self,
    ) -> BoxFuture<'_, Result<Vec<tgrs_core::model::ContactRecord>, ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            state
                .users
                .values()
                .map(|u| tgrs_core::model::ContactRecord {
                    user_id: u.id,
                    first_name: u.first_name.clone(),
                    last_name: u.last_name.clone(),
                    phone_number: u.phone_number.clone(),
                    username: u.active_usernames.first().cloned().unwrap_or_default(),
                    is_online: u.status.is_online(),
                })
                .collect()
        });
        Box::pin(async move { res })
    }

    #[cfg(feature = "contacts")]
    fn add_contact(
        &self,
        user_id: Option<i64>,
        phone: String,
        first_name: String,
        last_name: String,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            let id = user_id.unwrap_or_else(|| state.users.len() as i64 + 1000);
            state.users.insert(
                id,
                UserRecord {
                    id,
                    first_name,
                    last_name,
                    phone_number: phone,
                    ..UserRecord::default()
                },
            );
        });
        Box::pin(async move { res })
    }

    #[cfg(feature = "contacts")]
    fn delete_contact(&self, user_id: i64) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            state.users.remove(&user_id);
        });
        Box::pin(async move { res })
    }

    #[cfg(feature = "contacts")]
    fn share_contact(
        &self,
        to: Destination,
        contact: tgrs_core::model::MessageContact,
    ) -> BoxFuture<'_, Result<MessageEntry, ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            state.next_message_id += 1;
            let label = format!("👤 {} ({})", contact.full_name(), contact.phone_number);
            let entry = MessageEntry::plain(
                state.next_message_id,
                TdMessageSender::User(state.me.id),
                &label,
                1_700_000_000,
            )
            .with_contact(Some(contact));
            state
                .messages
                .entry(to.chat_id)
                .or_default()
                .push(entry.clone());
            entry
        });
        Box::pin(async move { res })
    }

    #[cfg(feature = "scheduled-messages")]
    fn send_scheduled_message(
        &self,
        to: Destination,
        text: String,
        spec: tgrs_core::model::ScheduleSpec,
    ) -> BoxFuture<'_, Result<MessageEntry, ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            state.next_message_id += 1;
            let entry = MessageEntry::plain(
                state.next_message_id,
                TdMessageSender::User(state.me.id),
                &text,
                spec.tl_schedule_date(),
            );
            state
                .messages
                .entry(to.chat_id)
                .or_default()
                .push(entry.clone());
            entry
        });
        Box::pin(async move { res })
    }

    #[cfg(feature = "scheduled-messages")]
    fn get_scheduled_messages(
        &self,
        _chat_id: i64,
    ) -> BoxFuture<'_, Result<Vec<tgrs_core::model::ScheduledMessageEntry>, ClientError>> {
        Box::pin(async move { Ok(Vec::new()) })
    }

    #[cfg(feature = "scheduled-messages")]
    fn send_scheduled_now(
        &self,
        _chat_id: i64,
        _message_ids: Vec<i64>,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move { Ok(()) })
    }

    #[cfg(feature = "scheduled-messages")]
    fn delete_scheduled_messages(
        &self,
        _chat_id: i64,
        _message_ids: Vec<i64>,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move { Ok(()) })
    }

    #[cfg(feature = "bot-keyboards")]
    fn get_bot_callback_answer(
        &self,
        _chat_id: i64,
        _message_id: i64,
        _data: Vec<u8>,
    ) -> BoxFuture<'_, Result<tgrs_core::model::CallbackAnswer, ClientError>> {
        Box::pin(async move {
            Ok(tgrs_core::model::CallbackAnswer {
                message: Some("Callback acknowledged".to_owned()),
                alert: false,
                url: None,
            })
        })
    }

    #[cfg(feature = "extended-profile")]
    fn get_web_authorizations(
        &self,
    ) -> BoxFuture<'_, Result<Vec<tgrs_core::model::WebAuthorization>, ClientError>> {
        Box::pin(async move { Ok(Vec::new()) })
    }

    #[cfg(feature = "extended-profile")]
    fn reset_web_authorization(&self, _hash: i64) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move { Ok(()) })
    }

    #[cfg(feature = "extended-profile")]
    fn reset_all_web_authorizations(&self) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move { Ok(()) })
    }

    #[cfg(feature = "extended-profile")]
    fn update_birthday(
        &self,
        _birthday: Option<tgrs_core::model::Birthdate>,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move { Ok(()) })
    }

    #[cfg(feature = "extended-profile")]
    fn update_personal_channel(
        &self,
        _channel_id: Option<i64>,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move { Ok(()) })
    }

    #[cfg(feature = "extended-profile")]
    fn update_profile_color(
        &self,
        _color_id: Option<i32>,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move { Ok(()) })
    }

    #[cfg(feature = "tdesktop-theme")]
    fn get_cloud_themes(
        &self,
    ) -> BoxFuture<'_, Result<Vec<tgrs_core::model::CloudTheme>, ClientError>> {
        Box::pin(async move { Ok(Vec::new()) })
    }

    #[cfg(feature = "tdesktop-theme")]
    fn install_cloud_theme(
        &self,
        _id: i64,
        _access_hash: i64,
        _is_dark: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move { Ok(()) })
    }

    #[cfg(feature = "tdesktop-theme")]
    fn create_cloud_theme(
        &self,
        draft: tgrs_core::model::CloudThemeDraft,
    ) -> BoxFuture<'_, Result<tgrs_core::model::CloudTheme, ClientError>> {
        Box::pin(async move {
            Ok(tgrs_core::model::CloudTheme {
                id: 1001,
                access_hash: 1,
                slug: "custom".to_owned(),
                title: draft.title,
                accent_color: draft.accent_color,
                is_default: false,
                is_dark: draft.is_dark,
            })
        })
    }

    #[cfg(feature = "tdesktop-theme")]
    fn update_cloud_theme(
        &self,
        id: i64,
        access_hash: i64,
        draft: tgrs_core::model::CloudThemeDraft,
    ) -> BoxFuture<'_, Result<tgrs_core::model::CloudTheme, ClientError>> {
        Box::pin(async move {
            Ok(tgrs_core::model::CloudTheme {
                id,
                access_hash,
                slug: "custom".to_owned(),
                title: draft.title,
                accent_color: draft.accent_color,
                is_default: false,
                is_dark: draft.is_dark,
            })
        })
    }

    #[cfg(feature = "tdesktop-theme")]
    fn save_cloud_theme(
        &self,
        _id: i64,
        _access_hash: i64,
        _unsave: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move { Ok(()) })
    }

    fn download_file_chunk(
        &self,
        file_id: i32,
        offset: i64,
        limit: usize,
    ) -> BoxFuture<'_, Result<FileChunk, ClientError>> {
        let state = self.state.lock().unwrap();
        let res = Self::check_online(&state).and_then(|()| {
            if state.expired_file_refs.contains(&file_id) {
                return Err(ClientError::new(400, "FILE_REFERENCE_EXPIRED"));
            }
            let data = state
                .files
                .get(&file_id)
                .ok_or_else(|| ClientError::new(404, "FILE_NOT_FOUND"))?;
            let start = (offset.max(0) as usize).min(data.len());
            let end = (start + limit).min(data.len());
            Ok(FileChunk {
                bytes: data[start..end].to_vec(),
                total_size: data.len() as i64,
                eof: end >= data.len(),
            })
        });
        Box::pin(async move { res })
    }

    fn refresh_file_reference(&self, file_id: i32) -> BoxFuture<'_, Result<(), ClientError>> {
        let mut state = self.state.lock().unwrap();
        let res = Self::check_online(&state).map(|()| {
            state.expired_file_refs.remove(&file_id);
            *state.file_ref_refreshes.entry(file_id).or_insert(0) += 1;
        });
        Box::pin(async move { res })
    }
}
