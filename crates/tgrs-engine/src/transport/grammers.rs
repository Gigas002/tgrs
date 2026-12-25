//! Live MTProto transport adapter backed by our independent `grammers` workspace.
//!
//! Bridges `tgrs-engine`'s [`MtprotoTransport`] contract to `grammers-client`,
//! `grammers-mtsender`, `grammers-session`, and `grammers-tl-types`, storing
//! generated MTProto authorization keys encrypted-at-rest in [`EngineDb`].

use std::collections::HashMap;
use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddrV4, SocketAddrV6};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use grammers_client::client::PasswordToken;
use grammers_client::{Client as GrammersClient, SignInError};
use grammers_mtsender::{ConnectionParams, InvocationError, SenderPool, SenderPoolFatHandle};
use grammers_session::storages::{MemorySession, MemorySessionError};
use grammers_session::types::{
    DcOption, PeerAuth, PeerId, PeerInfo, UpdateState as SessionUpdateState, UpdatesState,
};
use grammers_session::{BoxFuture as SessionBoxFuture, Session};
use grammers_tl_types as tl;
use tokio::sync::Mutex as AsyncMutex;
use zeroize::Zeroizing;

use tgrs_core::client::{ClientParams, Proxy, ProxyKind};
#[cfg(feature = "sponsored-messages")]
use tgrs_core::model::SponsoredMessage;
use tgrs_core::model::{
    BasicGroupFullRecord, BasicGroupRecord, BlockedSender, ChatPeerKind, ChatPosition, ChatRecord,
    ClientError, Destination, ForwardOrigin, InlineBotResult, InlineQueryResponse,
    InlineResultKind, MessageEntry, MessageTopicRef, NotificationOption, NotificationScope,
    NotificationSettings, NotificationTarget, PrivacyRules, PrivacySetting, PrivacySettings,
    ProfileChange, Reaction, ReportStep, ScopeSettings, SendAs, SessionEntry, SharedMediaFilter,
    StickerEntry, StickerSetEntry, SupergroupFullRecord, SupergroupRecord, TdChatList,
    TdMessageReplyTo, TdMessageReplyToMessage, TdMessageSender, TopicEntry, UserFullRecord,
    UserKind, UserRecord, UserStatusKind,
};

use crate::db::{EngineDb, UpdateState};
use crate::updates::EngineUpdate;

use super::{AuthChallenge, BoxFuture, FileChunk, LoadedProfile, MtprotoTransport};

/// Error returned by [`EngineSessionAdapter`].
#[derive(Debug)]
pub struct EngineSessionError(String);

impl fmt::Display for EngineSessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for EngineSessionError {}

impl From<MemorySessionError> for EngineSessionError {
    fn from(err: MemorySessionError) -> Self {
        Self(err.to_string())
    }
}

/// Bridges `grammers_session::Session` into `tgrs-engine`'s encrypted [`EngineDb`].
///
/// Keeps fast in-memory peer/DC/update caches via [`MemorySession`] while
/// persisting every generated datacenter authorization key encrypted-at-rest
/// through [`EngineDb::save_auth_key`].
pub struct EngineSessionAdapter {
    memory: MemorySession,
    db: EngineDb,
    encryption_key: Zeroizing<String>,
}

impl fmt::Debug for EngineSessionAdapter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EngineSessionAdapter")
            .field("encrypted", &!self.encryption_key.is_empty())
            .finish_non_exhaustive()
    }
}

impl EngineSessionAdapter {
    /// Creates a new session adapter; seeds official Telegram test DCs when `use_test_dc` is true.
    pub fn new(db: EngineDb, encryption_key: Zeroizing<String>, use_test_dc: bool) -> Self {
        let memory = MemorySession::default();
        if use_test_dc {
            // Official Telegram test datacenter endpoints (DC 1..=3).
            let test_dcs: [(i32, [u8; 4]); 3] = [
                (1, [149, 154, 175, 10]),
                (2, [149, 154, 167, 40]),
                (3, [149, 154, 175, 117]),
            ];
            let mut data = grammers_session::SessionData::default();
            data.dc_options.clear();
            for (id, octets) in test_dcs {
                let v4 = Ipv4Addr::from(octets);
                let v6 = v4.to_ipv6_mapped();
                data.dc_options.insert(
                    id,
                    DcOption {
                        id,
                        ipv4: SocketAddrV4::new(v4, 443),
                        ipv6: SocketAddrV6::new(v6, 443, 0, 0),
                        auth_key: None,
                    },
                );
            }
            return Self {
                memory: MemorySession::from(data),
                db,
                encryption_key,
            };
        }
        Self {
            memory,
            db,
            encryption_key,
        }
    }

    /// Seeds a decrypted 256-byte MTProto auth key into `dc_id`'s cached [`DcOption`].
    pub async fn seed_auth_key(
        &self,
        dc_id: i32,
        auth_key: &[u8],
    ) -> Result<(), EngineSessionError> {
        let key: [u8; 256] = auth_key.try_into().map_err(|_| {
            EngineSessionError(format!("invalid auth key length: {}", auth_key.len()))
        })?;
        let mut opt = self.memory.dc_option(dc_id)?.unwrap_or(DcOption {
            id: dc_id,
            ipv4: SocketAddrV4::new(Ipv4Addr::new(149, 154, 167, 51), 443),
            ipv6: SocketAddrV6::new(Ipv6Addr::UNSPECIFIED, 443, 0, 0),
            auth_key: None,
        });
        opt.auth_key = Some(key);
        self.memory.set_dc_option(&opt).await?;
        self.memory.set_home_dc_id(dc_id).await?;
        Ok(())
    }

    /// Clears any cached auth key for `dc_id` (used when Telegram rejects a stale key with `-404`).
    pub async fn clear_auth_key(&self, dc_id: i32) {
        if let Ok(Some(mut opt)) = self.memory.dc_option(dc_id) {
            opt.auth_key = None;
            let _ = self.memory.set_dc_option(&opt).await;
        }
    }

    /// Returns the currently cached 256-byte auth key for `dc_id`, if present.
    pub fn cached_auth_key(&self, dc_id: i32) -> Option<Zeroizing<Vec<u8>>> {
        self.memory
            .dc_option(dc_id)
            .ok()
            .flatten()
            .and_then(|opt| opt.auth_key.map(|k| Zeroizing::new(k.to_vec())))
    }
}

impl Session for EngineSessionAdapter {
    type Error = EngineSessionError;

    fn home_dc_id(&self) -> Result<i32, Self::Error> {
        Ok(self.memory.home_dc_id()?)
    }

    fn set_home_dc_id(&self, dc_id: i32) -> SessionBoxFuture<'_, Result<(), Self::Error>> {
        Box::pin(async move {
            self.memory.set_home_dc_id(dc_id).await?;
            Ok(())
        })
    }

    fn dc_option(&self, dc_id: i32) -> Result<Option<DcOption>, Self::Error> {
        Ok(self.memory.dc_option(dc_id)?)
    }

    fn set_dc_option(&self, dc_option: &DcOption) -> SessionBoxFuture<'_, Result<(), Self::Error>> {
        let dc_option = dc_option.clone();
        Box::pin(async move {
            self.memory.set_dc_option(&dc_option).await?;
            if let Some(auth_key) = dc_option.auth_key {
                let now = unix_now();
                self.db
                    .save_auth_key(dc_option.id, &self.encryption_key, &auth_key, now)
                    .await
                    .map_err(|e| EngineSessionError(e.to_string()))?;
            }
            Ok(())
        })
    }

    fn peer(&self, peer: PeerId) -> SessionBoxFuture<'_, Result<Option<PeerInfo>, Self::Error>> {
        Box::pin(async move { Ok(self.memory.peer(peer).await?) })
    }

    fn cache_peer(&self, peer: PeerInfo) -> SessionBoxFuture<'_, Result<(), Self::Error>> {
        Box::pin(async move {
            self.memory.cache_peer(peer).await?;
            Ok(())
        })
    }

    fn updates_state(&self) -> SessionBoxFuture<'_, Result<UpdatesState, Self::Error>> {
        Box::pin(async move { Ok(self.memory.updates_state().await?) })
    }

    fn set_update_state(
        &self,
        update: SessionUpdateState,
    ) -> SessionBoxFuture<'_, Result<(), Self::Error>> {
        Box::pin(async move {
            self.memory.set_update_state(update).await?;
            Ok(())
        })
    }
}

/// Converts a backend-neutral [`Proxy`] into the URL format accepted by `grammers-mtsender`.
pub fn proxy_to_url(proxy: &Proxy) -> String {
    let host = if proxy.server.contains(':') && !proxy.server.starts_with('[') {
        format!("[{}]", proxy.server)
    } else {
        proxy.server.clone()
    };
    let port = proxy.port.clamp(1, u16::MAX as i32);
    match &proxy.kind {
        ProxyKind::Socks5 { username, password } => {
            if username.is_empty() && password.is_empty() {
                format!("socks5://{host}:{port}")
            } else {
                format!(
                    "socks5://{}:{}@{host}:{port}",
                    percent_encode_userinfo(username),
                    percent_encode_userinfo(password)
                )
            }
        }
        ProxyKind::Http {
            username, password, ..
        } => {
            if username.is_empty() && password.is_empty() {
                format!("http://{host}:{port}")
            } else {
                format!(
                    "http://{}:{}@{host}:{port}",
                    percent_encode_userinfo(username),
                    percent_encode_userinfo(password)
                )
            }
        }
        ProxyKind::Mtproto { secret } => format!("mtproto://{secret}@{host}:{port}"),
    }
}

fn percent_encode_userinfo(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Maps a `grammers` [`InvocationError`] into a backend-neutral [`ClientError`],
/// preserving Telegram RPC codes and `FLOOD_WAIT_N` durations for the scheduler.
pub fn map_invocation_error(err: InvocationError) -> ClientError {
    match err {
        InvocationError::Rpc(rpc) => {
            let msg = match rpc.value {
                Some(v) => format!("{}_{v}", rpc.name),
                None => rpc.name,
            };
            ClientError::new(rpc.code, msg)
        }
        InvocationError::Io(io) => ClientError::new(503, io.to_string()),
        InvocationError::Dropped(msg) => ClientError::new(503, msg),
        InvocationError::InvalidDc => ClientError::new(400, "DC_ID_INVALID"),
        InvocationError::Deserialize(e) => ClientError::new(500, e.to_string()),
        InvocationError::Transport(e) => ClientError::new(503, e.to_string()),
        InvocationError::Session(e) => ClientError::new(500, e.to_string()),
        InvocationError::Authentication(e) => ClientError::new(401, e.to_string()),
    }
}

#[derive(Clone)]
struct RegisteredFile {
    dc_id: i32,
    location: tl::enums::InputFileLocation,
    total_size: i64,
    chat_id: i64,
    message_id: i32,
}

#[derive(Default)]
struct PeerCache {
    /// `chat_id -> InputPeer` (for users, chats, and channels/supergroups).
    input_peers: HashMap<i64, tl::enums::InputPeer>,
    /// `chat_id -> InputChannel` (only for supergroups/channels).
    input_channels: HashMap<i64, tl::enums::InputChannel>,
    /// `user_id -> access_hash`.
    user_hashes: HashMap<i64, i64>,
    /// `(chat_id, synthetic_msg_id) -> sponsored random_id`.
    #[cfg(feature = "sponsored-messages")]
    sponsored_random_ids: HashMap<(i64, i64), Vec<u8>>,
    /// `file_id -> RegisteredFile` for chunked downloads.
    files: HashMap<i32, RegisteredFile>,
}

struct ActivePool {
    client: GrammersClient,
    handle: SenderPoolFatHandle,
}

impl Drop for ActivePool {
    fn drop(&mut self) {
        self.handle.quit();
    }
}

#[derive(Clone)]
struct PendingLogin {
    phone: String,
    phone_code_hash: String,
}

/// Live MTProto transport implementing [`MtprotoTransport`] via our `grammers` fork.
pub struct GrammersTransport {
    params: ClientParams,
    session: Arc<EngineSessionAdapter>,
    pool: AsyncMutex<Option<ActivePool>>,
    pending_login: Mutex<Option<PendingLogin>>,
    password_token: Mutex<Option<PasswordToken>>,
    peers: Mutex<PeerCache>,
}

impl fmt::Debug for GrammersTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GrammersTransport")
            .field("api_id", &self.params.api_id)
            .field("use_test_dc", &self.params.use_test_dc)
            .field("has_proxy", &self.params.proxy.is_some())
            .finish_non_exhaustive()
    }
}

impl GrammersTransport {
    /// Creates a new live `grammers` transport bound to `params` and `db`.
    ///
    /// Does not open any network sockets until the first RPC is invoked.
    pub fn new(params: ClientParams, db: EngineDb) -> Self {
        let enc_key = Zeroizing::new(params.database_encryption_key.clone());
        let session = Arc::new(EngineSessionAdapter::new(db, enc_key, params.use_test_dc));
        Self {
            params,
            session,
            pool: AsyncMutex::new(None),
            pending_login: Mutex::new(None),
            password_token: Mutex::new(None),
            peers: Mutex::new(PeerCache::default()),
        }
    }

    async fn ensure_client(&self) -> Result<GrammersClient, ClientError> {
        let mut guard = self.pool.lock().await;
        if let Some(active) = guard.as_ref() {
            return Ok(active.client.clone());
        }

        let mut conn = ConnectionParams::default();
        if !self.params.device_model.is_empty() {
            conn.device_model = self.params.device_model.clone();
        }
        if !self.params.system_version.is_empty() {
            conn.system_version = self.params.system_version.clone();
        }
        if !self.params.application_version.is_empty() {
            conn.app_version = self.params.application_version.clone();
        }
        if !self.params.system_language_code.is_empty() {
            conn.system_lang_code = self.params.system_language_code.clone();
            conn.lang_code = self.params.system_language_code.clone();
        }
        conn.proxy_url = self.params.proxy.as_ref().map(proxy_to_url);

        let SenderPool { runner, handle, .. } =
            SenderPool::with_configuration(Arc::clone(&self.session), self.params.api_id, conn);
        let client = GrammersClient::new(handle.clone());
        drop(tokio::spawn(runner.run()));

        *guard = Some(ActivePool {
            client: client.clone(),
            handle,
        });
        Ok(client)
    }

    fn resolve_input_peer(&self, chat_id: i64) -> tl::enums::InputPeer {
        if let Some(peer) = self.peers.lock().unwrap().input_peers.get(&chat_id) {
            return peer.clone();
        }
        if chat_id > 0 {
            let access_hash = self
                .peers
                .lock()
                .unwrap()
                .user_hashes
                .get(&chat_id)
                .copied()
                .unwrap_or(0);
            tl::enums::InputPeer::User(tl::types::InputPeerUser {
                user_id: chat_id,
                access_hash,
            })
        } else if let Some(channel_id) = bot_api_channel_id(chat_id) {
            tl::enums::InputPeer::Channel(tl::types::InputPeerChannel {
                channel_id,
                access_hash: 0,
            })
        } else {
            tl::enums::InputPeer::Chat(tl::types::InputPeerChat { chat_id: -chat_id })
        }
    }

    fn resolve_input_channel(&self, chat_id: i64) -> Option<tl::enums::InputChannel> {
        if let Some(ch) = self.peers.lock().unwrap().input_channels.get(&chat_id) {
            return Some(ch.clone());
        }
        bot_api_channel_id(chat_id).map(|channel_id| {
            tl::enums::InputChannel::Channel(tl::types::InputChannel {
                channel_id,
                access_hash: 0,
            })
        })
    }

    fn remember_users(&self, users: &[tl::enums::User]) -> Vec<UserRecord> {
        let mut cache = self.peers.lock().unwrap();
        let mut records = Vec::with_capacity(users.len());
        for user in users {
            if let tl::enums::User::User(u) = user {
                let hash = u.access_hash.unwrap_or(0);
                cache.user_hashes.insert(u.id, hash);
                cache.input_peers.insert(
                    u.id,
                    tl::enums::InputPeer::User(tl::types::InputPeerUser {
                        user_id: u.id,
                        access_hash: hash,
                    }),
                );
                records.push(user_from_tl(u));
            }
        }
        records
    }

    fn remember_chats(&self, chats: &[tl::enums::Chat]) {
        let mut cache = self.peers.lock().unwrap();
        for chat in chats {
            match chat {
                tl::enums::Chat::Chat(c) => {
                    let chat_id = -c.id;
                    cache.input_peers.insert(
                        chat_id,
                        tl::enums::InputPeer::Chat(tl::types::InputPeerChat { chat_id: c.id }),
                    );
                }
                tl::enums::Chat::Channel(ch) => {
                    let chat_id = channel_to_bot_api_id(ch.id);
                    let hash = ch.access_hash.unwrap_or(0);
                    cache.input_peers.insert(
                        chat_id,
                        tl::enums::InputPeer::Channel(tl::types::InputPeerChannel {
                            channel_id: ch.id,
                            access_hash: hash,
                        }),
                    );
                    cache.input_channels.insert(
                        chat_id,
                        tl::enums::InputChannel::Channel(tl::types::InputChannel {
                            channel_id: ch.id,
                            access_hash: hash,
                        }),
                    );
                }
                _ => {}
            }
        }
    }

    async fn finish_authorization(
        &self,
        client: &GrammersClient,
        auth: tl::types::auth::Authorization,
    ) -> Result<AuthChallenge, ClientError> {
        let user_enum = auth.user;
        self.remember_users(std::slice::from_ref(&user_enum));
        if let tl::enums::User::User(ref u) = user_enum {
            let _ = self
                .session
                .cache_peer(PeerInfo::User {
                    id: u.id,
                    auth: u.access_hash.map(PeerAuth::from_hash),
                    bot: Some(u.bot),
                    is_self: Some(true),
                })
                .await;
        }
        if let Ok(tl::enums::updates::State::State(state)) =
            client.invoke(&tl::functions::updates::GetState {}).await
        {
            let _ = self
                .session
                .set_update_state(SessionUpdateState::All(UpdatesState {
                    pts: state.pts,
                    qts: state.qts,
                    date: state.date,
                    seq: state.seq,
                    channels: Vec::new(),
                }))
                .await;
        }
        let record = user_enum_from_tl(&user_enum);
        Ok(self.build_authorized_challenge(record))
    }

    async fn export_login_token(&self) -> Result<AuthChallenge, ClientError> {
        let client = self.ensure_client().await?;
        let req = tl::functions::auth::ExportLoginToken {
            api_id: self.params.api_id,
            api_hash: self.params.api_hash.clone(),
            except_ids: Vec::new(),
        };
        let res = client.invoke(&req).await;
        match res {
            Ok(tl::enums::auth::LoginToken::Token(tok)) => {
                let encoded = URL_SAFE_NO_PAD.encode(&tok.token);
                Ok(AuthChallenge::WaitQrConfirmation {
                    link: format!("tg://login?token={encoded}"),
                })
            }
            Ok(tl::enums::auth::LoginToken::MigrateTo(mig)) => {
                tracing::info!(dc_id = mig.dc_id, "QR login migrating to DC");
                let _ = self.session.set_home_dc_id(mig.dc_id).await;
                let import = tl::functions::auth::ImportLoginToken { token: mig.token };
                match client.invoke_in_dc(mig.dc_id, &import).await {
                    Ok(tl::enums::auth::LoginToken::Success(s)) => match s.authorization {
                        tl::enums::auth::Authorization::Authorization(auth) => {
                            tracing::info!("QR login succeeded after DC migration");
                            self.finish_authorization(&client, auth).await
                        }
                        tl::enums::auth::Authorization::SignUpRequired(_) => {
                            Ok(AuthChallenge::NeedRegistration)
                        }
                    },
                    Ok(tl::enums::auth::LoginToken::Token(tok)) => {
                        let encoded = URL_SAFE_NO_PAD.encode(&tok.token);
                        Ok(AuthChallenge::WaitQrConfirmation {
                            link: format!("tg://login?token={encoded}"),
                        })
                    }
                    Ok(tl::enums::auth::LoginToken::MigrateTo(_)) => {
                        Err(ClientError::new(500, "UNEXPECTED_NESTED_QR_MIGRATION"))
                    }
                    Err(InvocationError::Rpc(ref rpc)) if rpc.name == "SESSION_PASSWORD_NEEDED" => {
                        tracing::info!("QR login requires 2FA password after DC migration");
                        let tl::enums::account::Password::Password(pw) = client
                            .invoke(&tl::functions::account::GetPassword {})
                            .await
                            .map_err(map_invocation_error)?;
                        *self.password_token.lock().unwrap() = Some(PasswordToken::new(pw));
                        Ok(AuthChallenge::NeedPassword)
                    }
                    Err(e) => Err(map_invocation_error(e)),
                }
            }
            Ok(tl::enums::auth::LoginToken::Success(s)) => match s.authorization {
                tl::enums::auth::Authorization::Authorization(auth) => {
                    tracing::info!("QR login succeeded");
                    self.finish_authorization(&client, auth).await
                }
                tl::enums::auth::Authorization::SignUpRequired(_) => {
                    Ok(AuthChallenge::NeedRegistration)
                }
            },
            Err(InvocationError::Rpc(ref rpc)) if rpc.name == "SESSION_PASSWORD_NEEDED" => {
                tracing::info!("QR login requires 2FA password");
                let tl::enums::account::Password::Password(pw) = client
                    .invoke(&tl::functions::account::GetPassword {})
                    .await
                    .map_err(map_invocation_error)?;
                *self.password_token.lock().unwrap() = Some(PasswordToken::new(pw));
                Ok(AuthChallenge::NeedPassword)
            }
            Err(e) => Err(map_invocation_error(e)),
        }
    }

    fn build_authorized_challenge(&self, user: UserRecord) -> AuthChallenge {
        let dc_id = self.session.home_dc_id().unwrap_or(2);
        let auth_key = self
            .session
            .cached_auth_key(dc_id)
            .unwrap_or_else(|| Zeroizing::new(Vec::new()));
        AuthChallenge::Authorized {
            user,
            dc_id,
            auth_key,
        }
    }
}

impl MtprotoTransport for GrammersTransport {
    fn auth_state<'a>(
        &'a self,
        dc_id: i32,
        existing_key: Option<&'a [u8]>,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>> {
        Box::pin(async move {
            let mut seeded = false;
            if let Some(key) = existing_key
                && key.len() == 256
            {
                let _ = self.session.seed_auth_key(dc_id, key).await;
                seeded = true;
            }
            let client = self.ensure_client().await?;
            match client.is_authorized().await {
                Ok(true) => {
                    let me = self.get_me().await?;
                    Ok(self.build_authorized_challenge(me))
                }
                Ok(false) => Ok(AuthChallenge::NeedLogin),
                Err(e) if seeded && e.to_string().contains("-404") => {
                    tracing::warn!(
                        dc_id,
                        "persisted auth key rejected with -404; negotiating fresh key"
                    );
                    *self.pool.lock().await = None;
                    self.session.clear_auth_key(dc_id).await;
                    let fresh_client = self.ensure_client().await?;
                    match fresh_client.is_authorized().await {
                        Ok(true) => {
                            let me = self.get_me().await?;
                            Ok(self.build_authorized_challenge(me))
                        }
                        Ok(false) => Ok(AuthChallenge::NeedLogin),
                        Err(err) => Err(map_invocation_error(err)),
                    }
                }
                Err(e) => Err(map_invocation_error(e)),
            }
        })
    }

    fn request_login_code<'a>(
        &'a self,
        phone_number: &'a str,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let phone = phone_number.trim().to_owned();
            let request = tl::functions::auth::SendCode {
                phone_number: phone.clone(),
                api_id: self.params.api_id,
                api_hash: self.params.api_hash.clone(),
                settings: tl::types::CodeSettings {
                    allow_flashcall: false,
                    current_number: false,
                    allow_app_hash: false,
                    allow_missed_call: false,
                    allow_firebase: false,
                    logout_tokens: None,
                    token: None,
                    app_sandbox: None,
                    unknown_number: false,
                }
                .into(),
            };

            let sent = match client.invoke(&request).await {
                Ok(x) => x,
                Err(InvocationError::Rpc(err)) if err.code == 303 => {
                    let new_dc_id = err
                        .value
                        .map(|v| v as i32)
                        .ok_or_else(|| ClientError::new(303, "PHONE_MIGRATE_MISSING_DC"))?;
                    tracing::info!(new_dc_id, "auth.sendCode migrating to DC");
                    self.session
                        .set_home_dc_id(new_dc_id)
                        .await
                        .map_err(|e| ClientError::new(500, e.to_string()))?;
                    client
                        .invoke(&request)
                        .await
                        .map_err(map_invocation_error)?
                }
                Err(err) => {
                    let mapped = map_invocation_error(err);
                    tracing::warn!(
                        code = mapped.code,
                        message = %mapped.message,
                        "auth.sendCode failed"
                    );
                    return Err(mapped);
                }
            };

            match sent {
                tl::enums::auth::SentCode::Code(code) => {
                    let home_dc = self.session.home_dc_id().unwrap_or(0);
                    let dc_ipv4 = self
                        .session
                        .dc_option(home_dc)
                        .ok()
                        .flatten()
                        .map(|o| o.ipv4);
                    tracing::info!(
                        use_test_dc = self.params.use_test_dc,
                        home_dc,
                        ?dc_ipv4,
                        sent_type = ?code.r#type,
                        next_type = ?code.next_type,
                        timeout = ?code.timeout,
                        "auth.sendCode succeeded; awaiting verification code"
                    );
                    *self.pending_login.lock().unwrap() = Some(PendingLogin {
                        phone,
                        phone_code_hash: code.phone_code_hash,
                    });
                    Ok(AuthChallenge::NeedCode)
                }
                tl::enums::auth::SentCode::Success(success) => {
                    tracing::info!("auth.sendCode returned immediate authorization");
                    match success.authorization {
                        tl::enums::auth::Authorization::Authorization(auth) => {
                            self.finish_authorization(&client, auth).await
                        }
                        tl::enums::auth::Authorization::SignUpRequired(_) => {
                            Ok(AuthChallenge::NeedRegistration)
                        }
                    }
                }
                tl::enums::auth::SentCode::PaymentRequired(_) => {
                    Err(ClientError::new(402, "AUTH_PAYMENT_REQUIRED"))
                }
            }
        })
    }

    fn submit_login_code<'a>(
        &'a self,
        code: &'a str,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let pending = self
                .pending_login
                .lock()
                .unwrap()
                .clone()
                .ok_or_else(|| ClientError::new(400, "LOGIN_TOKEN_MISSING"))?;
            let trimmed = code.trim().to_owned();
            let home_dc = self.session.home_dc_id().unwrap_or(0);
            tracing::info!(
                use_test_dc = self.params.use_test_dc,
                home_dc,
                code_len = trimmed.len(),
                all_digits = trimmed.bytes().all(|b| b.is_ascii_digit()),
                "invoking auth.signIn"
            );
            let req = tl::functions::auth::SignIn {
                phone_number: pending.phone.clone(),
                phone_code_hash: pending.phone_code_hash.clone(),
                phone_code: Some(trimmed),
                email_verification: None,
            };
            match client.invoke(&req).await {
                Ok(tl::enums::auth::Authorization::Authorization(auth)) => {
                    *self.pending_login.lock().unwrap() = None;
                    tracing::info!("auth.signIn succeeded");
                    self.finish_authorization(&client, auth).await
                }
                Ok(tl::enums::auth::Authorization::SignUpRequired(_)) => {
                    tracing::info!("auth.signIn requires registration (auth.signUp)");
                    Ok(AuthChallenge::NeedRegistration)
                }
                Err(InvocationError::Rpc(ref rpc)) if rpc.name == "SESSION_PASSWORD_NEEDED" => {
                    tracing::info!("auth.signIn requires 2FA password");
                    let tl::enums::account::Password::Password(pw) = client
                        .invoke(&tl::functions::account::GetPassword {})
                        .await
                        .map_err(map_invocation_error)?;
                    *self.password_token.lock().unwrap() = Some(PasswordToken::new(pw));
                    Ok(AuthChallenge::NeedPassword)
                }
                Err(err) => {
                    let mapped = map_invocation_error(err);
                    tracing::warn!(
                        code = mapped.code,
                        message = %mapped.message,
                        "auth.signIn failed"
                    );
                    Err(mapped)
                }
            }
        })
    }

    fn submit_email_address<'a>(
        &'a self,
        _email: &'a str,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>> {
        Box::pin(async {
            Err(ClientError::new(
                501,
                "EMAIL_LOGIN_NOT_REQUIRED_FOR_STANDARD_CODE_FLOW",
            ))
        })
    }

    fn submit_email_code<'a>(
        &'a self,
        _code: &'a str,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>> {
        Box::pin(async {
            Err(ClientError::new(
                501,
                "EMAIL_CODE_NOT_REQUIRED_FOR_STANDARD_CODE_FLOW",
            ))
        })
    }

    fn submit_password<'a>(
        &'a self,
        password: &'a str,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let token = self
                .password_token
                .lock()
                .unwrap()
                .take()
                .ok_or_else(|| ClientError::new(400, "PASSWORD_TOKEN_MISSING"))?;
            match client.check_password(token, password).await {
                Ok(user) => Ok(self.build_authorized_challenge(user_enum_from_tl(&user.raw))),
                Err(SignInError::InvalidPassword(pw)) => {
                    *self.password_token.lock().unwrap() = Some(pw);
                    Err(ClientError::new(400, "PASSWORD_HASH_INVALID"))
                }
                Err(SignInError::Other(e)) => Err(map_invocation_error(e)),
                Err(other) => Err(ClientError::new(400, other.to_string())),
            }
        })
    }

    fn submit_registration<'a>(
        &'a self,
        first_name: &'a str,
        last_name: &'a str,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let pending = self
                .pending_login
                .lock()
                .unwrap()
                .clone()
                .ok_or_else(|| ClientError::new(400, "LOGIN_TOKEN_MISSING"))?;
            let req = tl::functions::auth::SignUp {
                no_joined_notifications: false,
                phone_number: pending.phone,
                phone_code_hash: pending.phone_code_hash,
                first_name: first_name.trim().to_owned(),
                last_name: last_name.trim().to_owned(),
            };
            match client.invoke(&req).await {
                Ok(tl::enums::auth::Authorization::Authorization(auth)) => {
                    *self.pending_login.lock().unwrap() = None;
                    tracing::info!("auth.signUp succeeded");
                    self.finish_authorization(&client, auth).await
                }
                Ok(tl::enums::auth::Authorization::SignUpRequired(_)) => {
                    Err(ClientError::new(400, "SIGN_UP_STILL_REQUIRED"))
                }
                Err(err) => {
                    let mapped = map_invocation_error(err);
                    tracing::warn!(
                        code = mapped.code,
                        message = %mapped.message,
                        "auth.signUp failed"
                    );
                    Err(mapped)
                }
            }
        })
    }

    fn request_qr_login(&self) -> BoxFuture<'_, Result<AuthChallenge, ClientError>> {
        Box::pin(async move { self.export_login_token().await })
    }

    fn poll_qr_login(&self) -> BoxFuture<'_, Result<AuthChallenge, ClientError>> {
        Box::pin(async move {
            tokio::time::sleep(Duration::from_secs(2)).await;
            self.export_login_token().await
        })
    }

    fn log_out(&self) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            client.sign_out().await.map_err(map_invocation_error)?;
            Ok(())
        })
    }

    fn get_me(&self) -> BoxFuture<'_, Result<UserRecord, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let me = client.get_me().await.map_err(map_invocation_error)?;
            Ok(user_enum_from_tl(&me.raw))
        })
    }

    fn get_dialogs(
        &self,
        chat_list: TdChatList,
        limit: i32,
    ) -> BoxFuture<'_, Result<(Vec<ChatRecord>, Vec<UserRecord>), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let folder_id = match chat_list {
                TdChatList::Main => Some(0),
                TdChatList::Archive => Some(1),
                TdChatList::Folder(id) => Some(id),
            };
            let req = tl::functions::messages::GetDialogs {
                exclude_pinned: false,
                folder_id,
                offset_date: 0,
                offset_id: 0,
                offset_peer: tl::enums::InputPeer::Empty,
                limit: limit.clamp(1, 100),
                hash: 0,
            };
            let resp = client.invoke(&req).await.map_err(map_invocation_error)?;
            let (dialogs, messages, chats, users) = match resp {
                tl::enums::messages::Dialogs::Dialogs(d) => {
                    (d.dialogs, d.messages, d.chats, d.users)
                }
                tl::enums::messages::Dialogs::Slice(d) => (d.dialogs, d.messages, d.chats, d.users),
                tl::enums::messages::Dialogs::NotModified(_) => {
                    return Ok((Vec::new(), Vec::new()));
                }
            };

            let user_records = self.remember_users(&users);
            self.remember_chats(&chats);

            let user_by_id: HashMap<i64, &UserRecord> =
                user_records.iter().map(|u| (u.id, u)).collect();
            let mut chat_meta: HashMap<i64, (String, ChatPeerKind)> = HashMap::new();
            for c in &chats {
                match c {
                    tl::enums::Chat::Chat(g) => {
                        chat_meta.insert(
                            -g.id,
                            (g.title.clone(), ChatPeerKind::BasicGroup { group_id: g.id }),
                        );
                    }
                    tl::enums::Chat::Channel(ch) => {
                        chat_meta.insert(
                            channel_to_bot_api_id(ch.id),
                            (
                                ch.title.clone(),
                                ChatPeerKind::Supergroup {
                                    group_id: ch.id,
                                    is_channel: ch.broadcast,
                                },
                            ),
                        );
                    }
                    _ => {}
                }
            }

            let mut msg_by_key: HashMap<(i64, i32), MessageEntry> = HashMap::new();
            for m in &messages {
                if let Some((cid, entry)) = message_from_tl(m, None) {
                    msg_by_key.insert((cid, entry.id() as i32), entry);
                }
            }

            let mut out_chats = Vec::with_capacity(dialogs.len());
            for (idx, dlg) in dialogs.into_iter().enumerate() {
                if let tl::enums::Dialog::Dialog(d) = dlg {
                    let chat_id = peer_to_chat_id(&d.peer);
                    let (title, peer) = if let Some((t, p)) = chat_meta.get(&chat_id) {
                        (t.clone(), *p)
                    } else if let Some(u) = user_by_id.get(&chat_id) {
                        (u.full_name(), ChatPeerKind::Private { user_id: u.id })
                    } else {
                        (
                            format!("Chat {chat_id}"),
                            ChatPeerKind::Private { user_id: chat_id },
                        )
                    };
                    let last_message = msg_by_key.get(&(chat_id, d.top_message)).cloned();
                    let order = last_message
                        .as_ref()
                        .map_or((1_000_000 - idx as i64).max(1), |m| {
                            i64::from(m.timestamp()).max(1)
                        });
                    let is_muted = match d.notify_settings {
                        tl::enums::PeerNotifySettings::Settings(ref s) => {
                            s.silent.unwrap_or(false) || s.mute_until.unwrap_or(0) > 0
                        }
                    };
                    let draft = match d.draft {
                        Some(tl::enums::DraftMessage::Message(dm)) => dm.message,
                        _ => String::new(),
                    };
                    out_chats.push(ChatRecord {
                        id: chat_id,
                        title,
                        peer,
                        photo: None,
                        last_message,
                        positions: vec![ChatPosition {
                            list: chat_list,
                            order: if d.pinned {
                                order + (1i64 << 40)
                            } else {
                                order
                            },
                            is_pinned: d.pinned,
                        }],
                        last_read_inbox_message_id: i64::from(d.read_inbox_max_id),
                        last_read_outbox_message_id: i64::from(d.read_outbox_max_id),
                        unread_count: d.unread_count,
                        unread_mention_count: d.unread_mentions_count,
                        is_marked_as_unread: d.unread_mark,
                        is_muted,
                        is_blocked: false,
                        can_be_deleted_only_for_self: true,
                        can_be_deleted_for_all_users: matches!(peer, ChatPeerKind::Private { .. }),
                        draft,
                    });
                }
            }

            Ok((out_chats, user_records))
        })
    }

    fn get_history(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        from_message_id: i64,
        offset: i32,
        limit: i32,
    ) -> BoxFuture<'_, Result<Vec<MessageEntry>, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let peer = self.resolve_input_peer(chat_id);
            let resp = if let Some(top_msg_id) = topic_id {
                client
                    .invoke(&tl::functions::messages::GetReplies {
                        peer,
                        msg_id: top_msg_id,
                        offset_id: from_message_id as i32,
                        offset_date: 0,
                        add_offset: offset,
                        limit: limit.clamp(1, 100),
                        max_id: 0,
                        min_id: 0,
                        hash: 0,
                    })
                    .await
                    .map_err(map_invocation_error)?
            } else {
                client
                    .invoke(&tl::functions::messages::GetHistory {
                        peer,
                        offset_id: from_message_id as i32,
                        offset_date: 0,
                        add_offset: offset,
                        limit: limit.clamp(1, 100),
                        max_id: 0,
                        min_id: 0,
                        hash: 0,
                    })
                    .await
                    .map_err(map_invocation_error)?
            };
            Ok(extract_messages(resp, chat_id, self))
        })
    }

    fn get_difference(
        &self,
        state: UpdateState,
    ) -> BoxFuture<'_, Result<(UpdateState, Vec<EngineUpdate>), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let req = tl::functions::updates::GetDifference {
                pts: state.pts.max(1),
                pts_limit: None,
                pts_total_limit: None,
                date: state.date.max(1),
                qts: state.qts.max(0),
                qts_limit: None,
            };
            let diff = client.invoke(&req).await.map_err(map_invocation_error)?;
            let mut next = state;
            let mut events = Vec::new();
            match diff {
                tl::enums::updates::Difference::Empty(e) => {
                    next.date = e.date;
                    next.seq = e.seq;
                }
                tl::enums::updates::Difference::Difference(d) => {
                    self.remember_users(&d.users);
                    self.remember_chats(&d.chats);
                    let tl::enums::updates::State::State(s) = d.state;
                    next.pts = s.pts;
                    next.qts = s.qts;
                    next.date = s.date;
                    next.seq = s.seq;
                    for m in &d.new_messages {
                        if let Some((chat_id, message)) = message_from_tl(m, None) {
                            events.push(EngineUpdate::NewMessage {
                                chat_id,
                                topic: None,
                                message,
                                pts: Some(next.pts),
                                pts_count: 1,
                                silent: false,
                                chat_order: None,
                            });
                        }
                    }
                }
                tl::enums::updates::Difference::Slice(d) => {
                    self.remember_users(&d.users);
                    self.remember_chats(&d.chats);
                    let tl::enums::updates::State::State(s) = d.intermediate_state;
                    next.pts = s.pts;
                    next.qts = s.qts;
                    next.date = s.date;
                    next.seq = s.seq;
                    for m in &d.new_messages {
                        if let Some((chat_id, message)) = message_from_tl(m, None) {
                            events.push(EngineUpdate::NewMessage {
                                chat_id,
                                topic: None,
                                message,
                                pts: Some(next.pts),
                                pts_count: 1,
                                silent: false,
                                chat_order: None,
                            });
                        }
                    }
                }
                tl::enums::updates::Difference::TooLong(t) => {
                    next.pts = t.pts;
                }
            }
            Ok((next, events))
        })
    }

    fn mark_read(
        &self,
        chat_id: i64,
        max_message_id: i64,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            if let Some(channel) = self.resolve_input_channel(chat_id) {
                client
                    .invoke(&tl::functions::channels::ReadHistory {
                        channel,
                        max_id: max_message_id as i32,
                    })
                    .await
                    .map_err(map_invocation_error)?;
            } else {
                client
                    .invoke(&tl::functions::messages::ReadHistory {
                        peer: self.resolve_input_peer(chat_id),
                        max_id: max_message_id as i32,
                    })
                    .await
                    .map_err(map_invocation_error)?;
            }
            Ok(())
        })
    }

    fn set_online(&self, online: bool) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            client
                .invoke(&tl::functions::account::UpdateStatus { offline: !online })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    fn send_typing(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            client
                .invoke(&tl::functions::messages::SetTyping {
                    peer: self.resolve_input_peer(chat_id),
                    top_msg_id: topic.map(topic_top_msg_id),
                    action: tl::enums::SendMessageAction::SendMessageTypingAction,
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    fn send_message(
        &self,
        to: Destination,
        text: String,
    ) -> BoxFuture<'_, Result<MessageEntry, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let reply_to = build_input_reply_to(&to);
            let req = tl::functions::messages::SendMessage {
                no_webpage: false,
                silent: false,
                background: false,
                clear_draft: true,
                noforwards: false,
                update_stickersets_order: false,
                invert_media: false,
                allow_paid_floodskip: false,
                peer: self.resolve_input_peer(to.chat_id),
                reply_to,
                message: text.clone(),
                random_id: random_i64(),
                reply_markup: None,
                entities: None,
                schedule_date: None,
                schedule_repeat_period: None,
                send_as: None,
                quick_reply_shortcut: None,
                effect: None,
                allow_paid_stars: None,
                suggested_post: None,
                rich_message: None,
            };
            let updates = client.invoke(&req).await.map_err(map_invocation_error)?;
            let id = extract_sent_message_id(&updates).unwrap_or_else(unix_now);
            Ok(MessageEntry::plain(
                id,
                TdMessageSender::User(0),
                &text,
                unix_now() as i32,
            ))
        })
    }

    fn send_files(
        &self,
        to: Destination,
        file_paths: Vec<String>,
        caption: String,
        send_as: SendAs,
    ) -> BoxFuture<'_, Result<Vec<MessageEntry>, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let peer = self.resolve_input_peer(to.chat_id);
            let mut sent = Vec::with_capacity(file_paths.len());
            for (idx, path) in file_paths.into_iter().enumerate() {
                let uploaded = client
                    .upload_file(&path)
                    .await
                    .map_err(|e| ClientError::new(500, e.to_string()))?;
                let media = match send_as {
                    SendAs::Photos => {
                        tl::enums::InputMedia::UploadedPhoto(tl::types::InputMediaUploadedPhoto {
                            spoiler: false,
                            live_photo: false,
                            file: uploaded.raw,
                            stickers: None,
                            ttl_seconds: None,
                            video: None,
                        })
                    }
                    SendAs::Files => tl::enums::InputMedia::UploadedDocument(
                        tl::types::InputMediaUploadedDocument {
                            nosound_video: false,
                            force_file: true,
                            spoiler: false,
                            file: uploaded.raw,
                            thumb: None,
                            mime_type: "application/octet-stream".into(),
                            attributes: Vec::new(),
                            stickers: None,
                            video_cover: None,
                            video_timestamp: None,
                            ttl_seconds: None,
                        },
                    ),
                };
                let msg_caption = if idx == 0 {
                    caption.clone()
                } else {
                    String::new()
                };
                let updates = client
                    .invoke(&tl::functions::messages::SendMedia {
                        silent: false,
                        background: false,
                        clear_draft: true,
                        noforwards: false,
                        update_stickersets_order: false,
                        invert_media: false,
                        allow_paid_floodskip: false,
                        peer: peer.clone(),
                        reply_to: build_input_reply_to(&to),
                        media,
                        message: msg_caption.clone(),
                        random_id: random_i64(),
                        reply_markup: None,
                        entities: None,
                        schedule_date: None,
                        schedule_repeat_period: None,
                        send_as: None,
                        quick_reply_shortcut: None,
                        effect: None,
                        allow_paid_stars: None,
                        suggested_post: None,
                    })
                    .await
                    .map_err(map_invocation_error)?;
                let id = extract_sent_message_id(&updates).unwrap_or_else(unix_now);
                sent.push(MessageEntry::plain(
                    id,
                    TdMessageSender::User(0),
                    &msg_caption,
                    unix_now() as i32,
                ));
            }
            Ok(sent)
        })
    }

    fn send_sticker(
        &self,
        to: Destination,
        sticker: StickerEntry,
    ) -> BoxFuture<'_, Result<MessageEntry, ClientError>> {
        self.send_message(to, sticker.emoji)
    }

    fn edit_message(
        &self,
        chat_id: i64,
        message_id: i64,
        text: String,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            client
                .invoke(&tl::functions::messages::EditMessage {
                    no_webpage: false,
                    invert_media: false,
                    peer: self.resolve_input_peer(chat_id),
                    id: message_id as i32,
                    message: Some(text),
                    media: None,
                    reply_markup: None,
                    entities: None,
                    schedule_date: None,
                    schedule_repeat_period: None,
                    quick_reply_shortcut_id: None,
                    rich_message: None,
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    fn delete_messages(
        &self,
        chat_id: i64,
        message_ids: Vec<i64>,
        revoke: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let id: Vec<i32> = message_ids.into_iter().map(|i| i as i32).collect();
            if let Some(channel) = self.resolve_input_channel(chat_id) {
                client
                    .invoke(&tl::functions::channels::DeleteMessages { channel, id })
                    .await
                    .map_err(map_invocation_error)?;
            } else {
                client
                    .invoke(&tl::functions::messages::DeleteMessages { revoke, id })
                    .await
                    .map_err(map_invocation_error)?;
            }
            Ok(())
        })
    }

    fn forward_messages(
        &self,
        chat_id: i64,
        from_chat_id: i64,
        message_ids: Vec<i64>,
        send_copy: bool,
    ) -> BoxFuture<'_, Result<usize, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let count = message_ids.len();
            let id: Vec<i32> = message_ids.into_iter().map(|i| i as i32).collect();
            let random_id: Vec<i64> = (0..count).map(|_| random_i64()).collect();
            client
                .invoke(&tl::functions::messages::ForwardMessages {
                    silent: false,
                    background: false,
                    with_my_score: false,
                    drop_author: send_copy,
                    drop_media_captions: false,
                    noforwards: false,
                    allow_paid_floodskip: false,
                    from_ephemeral: false,
                    from_peer: self.resolve_input_peer(from_chat_id),
                    id,
                    random_id,
                    to_peer: self.resolve_input_peer(chat_id),
                    top_msg_id: None,
                    reply_to: None,
                    schedule_date: None,
                    schedule_repeat_period: None,
                    send_as: None,
                    quick_reply_shortcut: None,
                    effect: None,
                    video_timestamp: None,
                    allow_paid_stars: None,
                    suggested_post: None,
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(count)
        })
    }

    fn set_pinned(
        &self,
        chat_id: i64,
        message_id: i64,
        pinned: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            client
                .invoke(&tl::functions::messages::UpdatePinnedMessage {
                    silent: false,
                    unpin: !pinned,
                    pm_oneside: false,
                    peer: self.resolve_input_peer(chat_id),
                    id: message_id as i32,
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    fn fetch_pinned(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
    ) -> BoxFuture<'_, Result<Vec<MessageEntry>, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let resp = client
                .invoke(&tl::functions::messages::Search {
                    peer: self.resolve_input_peer(chat_id),
                    q: String::new(),
                    from_id: None,
                    saved_peer_id: None,
                    saved_reaction: None,
                    top_msg_id: topic.map(topic_top_msg_id),
                    filter: tl::enums::MessagesFilter::InputMessagesFilterPinned,
                    min_date: 0,
                    max_date: 0,
                    offset_id: 0,
                    add_offset: 0,
                    limit: 50,
                    max_id: 0,
                    min_id: 0,
                    hash: 0,
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(extract_messages(resp, chat_id, self))
        })
    }

    fn available_reactions(
        &self,
        _chat_id: i64,
        _message_id: i64,
    ) -> BoxFuture<'_, Result<Vec<String>, ClientError>> {
        Box::pin(async {
            Ok(vec![
                "👍".into(),
                "❤".into(),
                "🔥".into(),
                "😂".into(),
                "😮".into(),
                "😢".into(),
            ])
        })
    }

    fn set_reaction(
        &self,
        chat_id: i64,
        message_id: i64,
        emoji: String,
        add: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let reaction = if add {
                Some(vec![tl::enums::Reaction::Emoji(tl::types::ReactionEmoji {
                    emoticon: emoji,
                })])
            } else {
                Some(Vec::new())
            };
            client
                .invoke(&tl::functions::messages::SendReaction {
                    big: false,
                    add_to_recent: add,
                    peer: self.resolve_input_peer(chat_id),
                    msg_id: message_id as i32,
                    reaction,
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    fn message_link(
        &self,
        chat_id: i64,
        message_id: i64,
    ) -> BoxFuture<'_, Result<String, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let channel = self
                .resolve_input_channel(chat_id)
                .ok_or_else(|| ClientError::new(400, "MESSAGE_LINK_REQUIRES_SUPERGROUP"))?;
            let tl::enums::ExportedMessageLink::Link(link) = client
                .invoke(&tl::functions::channels::ExportMessageLink {
                    grouped: false,
                    thread: false,
                    channel,
                    id: message_id as i32,
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(link.link)
        })
    }

    fn set_draft(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        text: String,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let reply_to = topic_id.map(|top_msg_id| {
                tl::enums::InputReplyTo::Message(tl::types::InputReplyToMessage {
                    reply_to_msg_id: top_msg_id,
                    top_msg_id: Some(top_msg_id),
                    reply_to_peer_id: None,
                    quote_text: None,
                    quote_entities: None,
                    quote_offset: None,
                    quote_rich: None,
                    monoforum_peer_id: None,
                    todo_item_id: None,
                    poll_option: None,
                })
            });
            client
                .invoke(&tl::functions::messages::SaveDraft {
                    no_webpage: false,
                    invert_media: false,
                    reply_to,
                    peer: self.resolve_input_peer(chat_id),
                    message: text,
                    entities: None,
                    media: None,
                    effect: None,
                    suggested_post: None,
                    rich_message: None,
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    fn set_chat_archived(
        &self,
        chat_id: i64,
        archived: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            client
                .invoke(&tl::functions::folders::EditPeerFolders {
                    folder_peers: vec![tl::enums::InputFolderPeer::Peer(
                        tl::types::InputFolderPeer {
                            peer: self.resolve_input_peer(chat_id),
                            folder_id: if archived { 1 } else { 0 },
                        },
                    )],
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    fn set_chat_pinned(
        &self,
        chat_id: i64,
        pinned: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            client
                .invoke(&tl::functions::messages::ToggleDialogPin {
                    pinned,
                    peer: tl::enums::InputDialogPeer::Peer(tl::types::InputDialogPeer {
                        peer: self.resolve_input_peer(chat_id),
                    }),
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    fn set_pinned_chats(
        &self,
        archived: bool,
        chat_ids: Vec<i64>,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let order = chat_ids
                .into_iter()
                .map(|cid| {
                    tl::enums::InputDialogPeer::Peer(tl::types::InputDialogPeer {
                        peer: self.resolve_input_peer(cid),
                    })
                })
                .collect();
            client
                .invoke(&tl::functions::messages::ReorderPinnedDialogs {
                    force: true,
                    folder_id: if archived { 1 } else { 0 },
                    order,
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    fn set_chat_unread_mark(
        &self,
        chat_id: i64,
        unread: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            client
                .invoke(&tl::functions::messages::MarkDialogUnread {
                    unread,
                    parent_peer: None,
                    peer: tl::enums::InputDialogPeer::Peer(tl::types::InputDialogPeer {
                        peer: self.resolve_input_peer(chat_id),
                    }),
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    fn leave_chat(&self, chat_id: i64) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            if let Some(channel) = self.resolve_input_channel(chat_id) {
                client
                    .invoke(&tl::functions::channels::LeaveChannel { channel })
                    .await
                    .map_err(map_invocation_error)?;
            } else {
                client
                    .invoke(&tl::functions::messages::DeleteHistory {
                        just_clear: false,
                        revoke: false,
                        peer: self.resolve_input_peer(chat_id),
                        max_id: 0,
                        min_date: None,
                        max_date: None,
                    })
                    .await
                    .map_err(map_invocation_error)?;
            }
            Ok(())
        })
    }

    fn delete_chat(&self, chat_id: i64) -> BoxFuture<'_, Result<(), ClientError>> {
        self.leave_chat(chat_id)
    }

    fn clear_chat_history(
        &self,
        chat_id: i64,
        for_everyone: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            client
                .invoke(&tl::functions::messages::DeleteHistory {
                    just_clear: true,
                    revoke: for_everyone,
                    peer: self.resolve_input_peer(chat_id),
                    max_id: 0,
                    min_date: None,
                    max_date: None,
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    fn search_public_chat<'a>(
        &'a self,
        username: &'a str,
    ) -> BoxFuture<'a, Result<ChatRecord, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let clean = username.trim_start_matches('@').to_owned();
            let tl::enums::contacts::ResolvedPeer::Peer(resolved) = client
                .invoke(&tl::functions::contacts::ResolveUsername {
                    username: clean,
                    referer: None,
                })
                .await
                .map_err(map_invocation_error)?;
            let users = self.remember_users(&resolved.users);
            self.remember_chats(&resolved.chats);

            let chat_id = peer_to_chat_id(&resolved.peer);
            let (title, peer) = if let Some(u) = users.iter().find(|u| u.id == chat_id) {
                (u.full_name(), ChatPeerKind::Private { user_id: u.id })
            } else if let Some(tl::enums::Chat::Channel(ch)) = resolved.chats.first() {
                (
                    ch.title.clone(),
                    ChatPeerKind::Supergroup {
                        group_id: ch.id,
                        is_channel: ch.broadcast,
                    },
                )
            } else if let Some(tl::enums::Chat::Chat(g)) = resolved.chats.first() {
                (g.title.clone(), ChatPeerKind::BasicGroup { group_id: g.id })
            } else {
                (
                    format!("@{username}"),
                    ChatPeerKind::Private { user_id: chat_id },
                )
            };

            Ok(ChatRecord {
                id: chat_id,
                title,
                peer,
                ..ChatRecord::default()
            })
        })
    }

    fn get_forum_topics(
        &self,
        chat_id: i64,
    ) -> BoxFuture<'_, Result<Vec<TopicEntry>, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let tl::enums::messages::ForumTopics::Topics(res) = client
                .invoke(&tl::functions::messages::GetForumTopics {
                    peer: self.resolve_input_peer(chat_id),
                    q: None,
                    icon_emoji_id: None,
                    closed: None,
                    offset_date: 0,
                    offset_id: 0,
                    offset_topic: 0,
                    limit: 100,
                })
                .await
                .map_err(map_invocation_error)?;
            let mut out = Vec::with_capacity(res.topics.len());
            for topic in res.topics {
                if let tl::enums::ForumTopic::Topic(t) = topic {
                    out.push(TopicEntry {
                        chat_id,
                        topic_id: t.id,
                        name: t.title,
                        is_general: t.id == 1,
                        is_pinned: t.pinned,
                        is_closed: t.closed,
                        is_hidden: t.hidden,
                        is_muted: match t.notify_settings {
                            tl::enums::PeerNotifySettings::Settings(s) => {
                                s.silent.unwrap_or(false) || s.mute_until.unwrap_or(0) > 0
                            }
                        },
                        order: i64::from(t.date),
                        unread_count: t.unread_count,
                        unread_mention_count: t.unread_mentions_count,
                        last_read_inbox_message_id: i64::from(t.read_inbox_max_id),
                        last_read_outbox_message_id: i64::from(t.read_outbox_max_id),
                        last_message: None,
                        draft: String::new(),
                    });
                }
            }
            Ok(out)
        })
    }

    fn search_chat_messages(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
        query: String,
        limit: i32,
    ) -> BoxFuture<'_, Result<Vec<MessageEntry>, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let resp = client
                .invoke(&tl::functions::messages::Search {
                    peer: self.resolve_input_peer(chat_id),
                    q: query,
                    from_id: None,
                    saved_peer_id: None,
                    saved_reaction: None,
                    top_msg_id: topic.map(topic_top_msg_id),
                    filter: tl::enums::MessagesFilter::InputMessagesFilterEmpty,
                    min_date: 0,
                    max_date: 0,
                    offset_id: 0,
                    add_offset: 0,
                    limit: limit.clamp(1, 100),
                    max_id: 0,
                    min_id: 0,
                    hash: 0,
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(extract_messages(resp, chat_id, self))
        })
    }

    fn search_global_messages(
        &self,
        query: String,
        limit: i32,
    ) -> BoxFuture<'_, Result<Vec<(i64, MessageEntry)>, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let resp = client
                .invoke(&tl::functions::messages::SearchGlobal {
                    broadcasts_only: false,
                    groups_only: false,
                    users_only: false,
                    folder_id: None,
                    community: None,
                    q: query,
                    filter: tl::enums::MessagesFilter::InputMessagesFilterEmpty,
                    min_date: 0,
                    max_date: 0,
                    offset_rate: 0,
                    offset_peer: tl::enums::InputPeer::Empty,
                    offset_id: 0,
                    limit: limit.clamp(1, 100),
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(extract_global_messages(resp, self))
        })
    }

    fn next_unread_mention(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
    ) -> BoxFuture<'_, Result<Option<MessageEntry>, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let resp = client
                .invoke(&tl::functions::messages::Search {
                    peer: self.resolve_input_peer(chat_id),
                    q: String::new(),
                    from_id: None,
                    saved_peer_id: None,
                    saved_reaction: None,
                    top_msg_id: topic.map(topic_top_msg_id),
                    filter: tl::enums::MessagesFilter::InputMessagesFilterEmpty,
                    min_date: 0,
                    max_date: 0,
                    offset_id: 0,
                    add_offset: 0,
                    limit: 1,
                    max_id: 0,
                    min_id: 0,
                    hash: 0,
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(extract_messages(resp, chat_id, self).into_iter().next())
        })
    }

    fn search_shared_media(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
        filter: SharedMediaFilter,
        from_message_id: i64,
        limit: i32,
    ) -> BoxFuture<'_, Result<Vec<MessageEntry>, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let tl_filter = match filter {
                SharedMediaFilter::Photos => tl::enums::MessagesFilter::InputMessagesFilterPhotos,
                SharedMediaFilter::Videos => tl::enums::MessagesFilter::InputMessagesFilterVideo,
                SharedMediaFilter::Files => tl::enums::MessagesFilter::InputMessagesFilterDocument,
                SharedMediaFilter::Links => tl::enums::MessagesFilter::InputMessagesFilterUrl,
                SharedMediaFilter::Music => tl::enums::MessagesFilter::InputMessagesFilterMusic,
                SharedMediaFilter::Voice => tl::enums::MessagesFilter::InputMessagesFilterVoice,
                SharedMediaFilter::Gifs => tl::enums::MessagesFilter::InputMessagesFilterGif,
            };
            let resp = client
                .invoke(&tl::functions::messages::Search {
                    peer: self.resolve_input_peer(chat_id),
                    q: String::new(),
                    from_id: None,
                    saved_peer_id: None,
                    saved_reaction: None,
                    top_msg_id: topic.map(topic_top_msg_id),
                    filter: tl_filter,
                    min_date: 0,
                    max_date: 0,
                    offset_id: from_message_id as i32,
                    add_offset: 0,
                    limit: limit.clamp(1, 100),
                    max_id: 0,
                    min_id: 0,
                    hash: 0,
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(extract_messages(resp, chat_id, self))
        })
    }

    fn query_inline_bot<'a>(
        &'a self,
        chat_id: i64,
        bot_username: &'a str,
        query: &'a str,
        offset: &'a str,
    ) -> BoxFuture<'a, Result<InlineQueryResponse, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let bot_chat = self.search_public_chat(bot_username).await?;
            let user_id = match bot_chat.peer {
                ChatPeerKind::Private { user_id } => user_id,
                _ => return Err(ClientError::new(400, "BOT_INVALID")),
            };
            let access_hash = self
                .peers
                .lock()
                .unwrap()
                .user_hashes
                .get(&user_id)
                .copied()
                .unwrap_or(0);
            let tl::enums::messages::BotResults::Results(res) = client
                .invoke(&tl::functions::messages::GetInlineBotResults {
                    bot: tl::enums::InputUser::User(tl::types::InputUser {
                        user_id,
                        access_hash,
                    }),
                    peer: self.resolve_input_peer(chat_id),
                    geo_point: None,
                    query: query.to_owned(),
                    offset: offset.to_owned(),
                })
                .await
                .map_err(map_invocation_error)?;
            let results = res
                .results
                .into_iter()
                .map(|r| match r {
                    tl::enums::BotInlineResult::Result(b) => InlineBotResult {
                        id: b.id,
                        title: b.title.unwrap_or_default(),
                        description: b.description.unwrap_or_default(),
                        kind: InlineResultKind::Article,
                        preview: None,
                        animation: None,
                    },
                    tl::enums::BotInlineResult::BotInlineMediaResult(b) => InlineBotResult {
                        id: b.id,
                        title: b.title.unwrap_or_default(),
                        description: b.description.unwrap_or_default(),
                        kind: InlineResultKind::Photo,
                        preview: None,
                        animation: None,
                    },
                })
                .collect();
            Ok(InlineQueryResponse {
                query_id: res.query_id,
                bot_username: bot_username.to_owned(),
                query: query.to_owned(),
                results,
                next_offset: res.next_offset.unwrap_or_default(),
            })
        })
    }

    fn send_inline_query_result(
        &self,
        to: Destination,
        query_id: i64,
        result_id: String,
    ) -> BoxFuture<'_, Result<MessageEntry, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let updates = client
                .invoke(&tl::functions::messages::SendInlineBotResult {
                    silent: false,
                    background: false,
                    clear_draft: true,
                    hide_via: false,
                    peer: self.resolve_input_peer(to.chat_id),
                    reply_to: build_input_reply_to(&to),
                    random_id: random_i64(),
                    query_id,
                    id: result_id.clone(),
                    schedule_date: None,
                    send_as: None,
                    quick_reply_shortcut: None,
                    allow_paid_stars: None,
                })
                .await
                .map_err(map_invocation_error)?;
            let id = extract_sent_message_id(&updates).unwrap_or_else(unix_now);
            Ok(MessageEntry::plain(
                id,
                TdMessageSender::User(0),
                "",
                unix_now() as i32,
            ))
        })
    }

    fn get_sticker_sets(&self) -> BoxFuture<'_, Result<Vec<StickerSetEntry>, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let resp = client
                .invoke(&tl::functions::messages::GetAllStickers { hash: 0 })
                .await
                .map_err(map_invocation_error)?;
            let sets = match resp {
                tl::enums::messages::AllStickers::Stickers(s) => s.sets,
                tl::enums::messages::AllStickers::NotModified => Vec::new(),
            };
            Ok(sets
                .into_iter()
                .map(|tl::enums::StickerSet::Set(s)| StickerSetEntry {
                    id: s.id,
                    title: s.title,
                    stickers: Vec::new(),
                    size: s.count.max(0) as usize,
                })
                .collect())
        })
    }

    fn get_sticker_set(&self, set_id: i64) -> BoxFuture<'_, Result<StickerSetEntry, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let resp = client
                .invoke(&tl::functions::messages::GetStickerSet {
                    stickerset: tl::enums::InputStickerSet::Id(tl::types::InputStickerSetId {
                        id: set_id,
                        access_hash: 0,
                    }),
                    hash: 0,
                })
                .await
                .map_err(map_invocation_error)?;
            match resp {
                tl::enums::messages::StickerSet::Set(s) => {
                    let tl::enums::StickerSet::Set(meta) = s.set;
                    Ok(StickerSetEntry {
                        id: meta.id,
                        title: meta.title,
                        stickers: Vec::new(),
                        size: meta.count.max(0) as usize,
                    })
                }
                tl::enums::messages::StickerSet::NotModified => {
                    Err(ClientError::new(304, "STICKERSET_NOT_MODIFIED"))
                }
            }
        })
    }

    fn set_chat_muted(&self, chat_id: i64, muted: bool) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            client
                .invoke(&tl::functions::account::UpdateNotifySettings {
                    peer: tl::enums::InputNotifyPeer::Peer(tl::types::InputNotifyPeer {
                        peer: self.resolve_input_peer(chat_id),
                    }),
                    settings: tl::enums::InputPeerNotifySettings::Settings(
                        tl::types::InputPeerNotifySettings {
                            show_previews: None,
                            silent: Some(muted),
                            mute_until: Some(if muted { i32::MAX } else { 0 }),
                            sound: None,
                            stories_muted: None,
                            stories_hide_sender: None,
                            stories_sound: None,
                        },
                    ),
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    fn notification_settings(
        &self,
        _chat_id: Option<i64>,
    ) -> BoxFuture<'_, Result<NotificationSettings, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let mut scopes = Vec::with_capacity(NotificationScope::ALL.len());
            for &scope in &NotificationScope::ALL {
                let peer = match scope {
                    NotificationScope::PrivateChats => tl::enums::InputNotifyPeer::InputNotifyUsers,
                    NotificationScope::Groups => tl::enums::InputNotifyPeer::InputNotifyChats,
                    NotificationScope::Channels => {
                        tl::enums::InputNotifyPeer::InputNotifyBroadcasts
                    }
                };
                let tl::enums::PeerNotifySettings::Settings(s) = client
                    .invoke(&tl::functions::account::GetNotifySettings { peer })
                    .await
                    .map_err(map_invocation_error)?;
                let muted = s.silent.unwrap_or(false) || s.mute_until.unwrap_or(0) > 0;
                scopes.push(ScopeSettings {
                    scope,
                    alerts: !muted,
                    preview: s.show_previews.unwrap_or(true),
                    mentions: true,
                    pinned_messages: true,
                });
            }
            Ok(NotificationSettings { scopes, chat: None })
        })
    }

    fn set_notification_option(
        &self,
        target: NotificationTarget,
        option: NotificationOption,
        value: Option<bool>,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let peer = match target {
                NotificationTarget::Scope(NotificationScope::PrivateChats) => {
                    tl::enums::InputNotifyPeer::InputNotifyUsers
                }
                NotificationTarget::Scope(NotificationScope::Groups) => {
                    tl::enums::InputNotifyPeer::InputNotifyChats
                }
                NotificationTarget::Scope(NotificationScope::Channels) => {
                    tl::enums::InputNotifyPeer::InputNotifyBroadcasts
                }
                NotificationTarget::Chat(chat_id) => {
                    tl::enums::InputNotifyPeer::Peer(tl::types::InputNotifyPeer {
                        peer: self.resolve_input_peer(chat_id),
                    })
                }
            };
            let mut settings = tl::types::InputPeerNotifySettings {
                show_previews: None,
                silent: None,
                mute_until: None,
                sound: None,
                stories_muted: None,
                stories_hide_sender: None,
                stories_sound: None,
            };
            match option {
                NotificationOption::Alerts => {
                    if let Some(enabled) = value {
                        settings.silent = Some(!enabled);
                        settings.mute_until = Some(if enabled { 0 } else { i32::MAX });
                    }
                }
                NotificationOption::Preview => {
                    settings.show_previews = value;
                }
                NotificationOption::Mentions | NotificationOption::PinnedMessages => {}
            }
            client
                .invoke(&tl::functions::account::UpdateNotifySettings {
                    peer,
                    settings: tl::enums::InputPeerNotifySettings::Settings(settings),
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    fn privacy_settings(&self) -> BoxFuture<'_, Result<PrivacySettings, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let tl::enums::GlobalPrivacySettings::Settings(global) = client
                .invoke(&tl::functions::account::GetGlobalPrivacySettings {})
                .await
                .map_err(map_invocation_error)?;
            let rules = PrivacySetting::ALL
                .iter()
                .map(|&s| (s, PrivacyRules::default()))
                .collect();
            Ok(PrivacySettings {
                rules,
                show_read_date: !global.hide_read_marks,
            })
        })
    }

    fn set_privacy_rules(
        &self,
        setting: PrivacySetting,
        _rules: PrivacyRules,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let key = privacy_key_for_setting(setting);
            client
                .invoke(&tl::functions::account::SetPrivacy {
                    key,
                    rules: vec![tl::enums::InputPrivacyRule::InputPrivacyValueAllowAll],
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    fn set_show_read_date(&self, show: bool) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let tl::enums::GlobalPrivacySettings::Settings(mut global) = client
                .invoke(&tl::functions::account::GetGlobalPrivacySettings {})
                .await
                .map_err(map_invocation_error)?;
            global.hide_read_marks = !show;
            client
                .invoke(&tl::functions::account::SetGlobalPrivacySettings {
                    settings: tl::enums::GlobalPrivacySettings::Settings(global),
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    fn set_sender_blocked(
        &self,
        sender: TdMessageSender,
        blocked: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let id = match sender {
                TdMessageSender::User(uid) => self.resolve_input_peer(uid),
                TdMessageSender::Chat(cid) => self.resolve_input_peer(cid),
            };
            if blocked {
                client
                    .invoke(&tl::functions::contacts::Block {
                        my_stories_from: false,
                        id,
                    })
                    .await
                    .map_err(map_invocation_error)?;
            } else {
                client
                    .invoke(&tl::functions::contacts::Unblock {
                        my_stories_from: false,
                        id,
                    })
                    .await
                    .map_err(map_invocation_error)?;
            }
            Ok(())
        })
    }

    fn blocked_senders(&self) -> BoxFuture<'_, Result<Vec<BlockedSender>, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let resp = client
                .invoke(&tl::functions::contacts::GetBlocked {
                    my_stories_from: false,
                    offset: 0,
                    limit: 100,
                })
                .await
                .map_err(map_invocation_error)?;
            let (blocked, users, chats) = match resp {
                tl::enums::contacts::Blocked::Blocked(b) => (b.blocked, b.users, b.chats),
                tl::enums::contacts::Blocked::Slice(b) => (b.blocked, b.users, b.chats),
            };
            let user_records = self.remember_users(&users);
            self.remember_chats(&chats);
            let user_map: HashMap<i64, String> =
                user_records.iter().map(|u| (u.id, u.full_name())).collect();
            Ok(blocked
                .into_iter()
                .map(|tl::enums::PeerBlocked::Blocked(b)| {
                    let cid = peer_to_chat_id(&b.peer_id);
                    let sender = match b.peer_id {
                        tl::enums::Peer::User(u) => TdMessageSender::User(u.user_id),
                        _ => TdMessageSender::Chat(cid),
                    };
                    let name = user_map
                        .get(&cid)
                        .cloned()
                        .unwrap_or_else(|| format!("Peer {cid}"));
                    BlockedSender { sender, name }
                })
                .collect())
        })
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
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let tl::enums::account::Authorizations::Authorizations(auths) = client
                .invoke(&tl::functions::account::GetAuthorizations {})
                .await
                .map_err(map_invocation_error)?;
            Ok(auths
                .authorizations
                .into_iter()
                .map(|tl::enums::Authorization::Authorization(a)| SessionEntry {
                    id: a.hash,
                    is_current: a.current,
                    is_unconfirmed: a.unconfirmed,
                    application: format!("{} {}", a.app_name, a.app_version)
                        .trim()
                        .to_owned(),
                    device: format!("{} {}", a.device_model, a.platform)
                        .trim()
                        .to_owned(),
                    location: a.country,
                    ip_address: a.ip,
                    last_active: tgrs_core::model::format_timestamp(a.date_active),
                    ..SessionEntry::default()
                })
                .collect())
        })
    }

    fn terminate_session(&self, session_id: i64) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            client
                .invoke(&tl::functions::account::ResetAuthorization { hash: session_id })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    fn terminate_other_sessions(&self) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            client
                .invoke(&tl::functions::auth::ResetAuthorizations {})
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    fn confirm_session(&self, session_id: i64) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            client
                .invoke(&tl::functions::account::ChangeAuthorizationSettings {
                    confirmed: true,
                    hash: session_id,
                    encrypted_requests_disabled: None,
                    call_requests_disabled: None,
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    fn change_profile(&self, change: ProfileChange) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            match change {
                ProfileChange::Name {
                    first_name,
                    last_name,
                } => {
                    client
                        .invoke(&tl::functions::account::UpdateProfile {
                            first_name: Some(first_name),
                            last_name: Some(last_name),
                            about: None,
                        })
                        .await
                        .map_err(map_invocation_error)?;
                }
                ProfileChange::Bio(bio) => {
                    client
                        .invoke(&tl::functions::account::UpdateProfile {
                            first_name: None,
                            last_name: None,
                            about: Some(bio),
                        })
                        .await
                        .map_err(map_invocation_error)?;
                }
                ProfileChange::Username(username) => {
                    client
                        .invoke(&tl::functions::account::UpdateUsername { username })
                        .await
                        .map_err(map_invocation_error)?;
                }
            }
            Ok(())
        })
    }

    fn load_profile(&self, chat_id: i64) -> BoxFuture<'_, Result<LoadedProfile, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            if chat_id > 0 {
                let access_hash = self
                    .peers
                    .lock()
                    .unwrap()
                    .user_hashes
                    .get(&chat_id)
                    .copied()
                    .unwrap_or(0);
                let tl::enums::users::UserFull::Full(full) = client
                    .invoke(&tl::functions::users::GetFullUser {
                        id: tl::enums::InputUser::User(tl::types::InputUser {
                            user_id: chat_id,
                            access_hash,
                        }),
                    })
                    .await
                    .map_err(map_invocation_error)?;
                let users = self.remember_users(&full.users);
                let user = users.into_iter().find(|u| u.id == chat_id);
                let tl::enums::UserFull::Full(uf) = full.full_user;
                Ok(LoadedProfile {
                    user,
                    user_full: Some((
                        chat_id,
                        UserFullRecord {
                            bio: uf.about.unwrap_or_default(),
                            ..UserFullRecord::default()
                        },
                    )),
                    ..LoadedProfile::default()
                })
            } else if let Some(channel) = self.resolve_input_channel(chat_id) {
                let tl::enums::messages::ChatFull::Full(full) = client
                    .invoke(&tl::functions::channels::GetFullChannel { channel })
                    .await
                    .map_err(map_invocation_error)?;
                self.remember_chats(&full.chats);
                let group_id = bot_api_channel_id(chat_id).unwrap_or(-chat_id);
                let (is_channel, username) = full
                    .chats
                    .iter()
                    .find_map(|c| match c {
                        tl::enums::Chat::Channel(ch) if ch.id == group_id => {
                            Some((ch.broadcast, ch.username.clone().unwrap_or_default()))
                        }
                        _ => None,
                    })
                    .unwrap_or((false, String::new()));
                let (description, member_count) = match full.full_chat {
                    tl::enums::ChatFull::ChannelFull(cf) => {
                        (cf.about, cf.participants_count.unwrap_or(0))
                    }
                    tl::enums::ChatFull::Full(bf) => (bf.about, 0),
                    tl::enums::ChatFull::CommunityFull(_) => (String::new(), 0),
                };
                Ok(LoadedProfile {
                    supergroup: Some(SupergroupRecord {
                        id: group_id,
                        is_channel,
                        member_count,
                        active_usernames: if username.is_empty() {
                            Vec::new()
                        } else {
                            vec![username]
                        },
                        ..SupergroupRecord::default()
                    }),
                    supergroup_full: Some((
                        group_id,
                        SupergroupFullRecord {
                            description,
                            member_count,
                        },
                    )),
                    ..LoadedProfile::default()
                })
            } else {
                let group_id = -chat_id;
                let tl::enums::messages::ChatFull::Full(full) = client
                    .invoke(&tl::functions::messages::GetFullChat { chat_id: group_id })
                    .await
                    .map_err(map_invocation_error)?;
                let description = match full.full_chat {
                    tl::enums::ChatFull::Full(bf) => bf.about,
                    tl::enums::ChatFull::ChannelFull(cf) => cf.about,
                    tl::enums::ChatFull::CommunityFull(_) => String::new(),
                };
                Ok(LoadedProfile {
                    basic_group: Some(BasicGroupRecord {
                        id: group_id,
                        ..BasicGroupRecord::default()
                    }),
                    basic_group_full: Some((
                        group_id,
                        BasicGroupFullRecord {
                            description,
                            ..BasicGroupFullRecord::default()
                        },
                    )),
                    ..LoadedProfile::default()
                })
            }
        })
    }

    #[cfg(feature = "sponsored-messages")]
    fn get_sponsored_messages(
        &self,
        chat_id: i64,
    ) -> BoxFuture<'_, Result<Vec<SponsoredMessage>, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let resp = client
                .invoke(&tl::functions::messages::GetSponsoredMessages {
                    peer: self.resolve_input_peer(chat_id),
                    msg_id: None,
                })
                .await
                .map_err(map_invocation_error)?;
            let messages = match resp {
                tl::enums::messages::SponsoredMessages::Messages(m) => m.messages,
                tl::enums::messages::SponsoredMessages::Empty => Vec::new(),
            };
            let mut cache = self.peers.lock().unwrap();
            let mut out = Vec::with_capacity(messages.len());
            for (idx, tl::enums::SponsoredMessage::Message(s)) in messages.into_iter().enumerate() {
                let synthetic_id = (idx as i64) + 1;
                cache
                    .sponsored_random_ids
                    .insert((chat_id, synthetic_id), s.random_id);
                out.push(SponsoredMessage {
                    message_id: synthetic_id,
                    is_recommended: s.recommended,
                    can_be_reported: s.can_report,
                    title: s.title,
                    body: s.message,
                    button_text: s.button_text,
                    sponsor_url: s.url,
                    sponsor_info: s.sponsor_info.unwrap_or_default(),
                    additional_info: s.additional_info.unwrap_or_default(),
                });
            }
            Ok(out)
        })
    }

    #[cfg(feature = "sponsored-messages")]
    fn view_sponsored_message(
        &self,
        chat_id: i64,
        message_id: i64,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let random_id = self
                .peers
                .lock()
                .unwrap()
                .sponsored_random_ids
                .get(&(chat_id, message_id))
                .cloned()
                .ok_or_else(|| ClientError::new(400, "SPONSORED_MESSAGE_NOT_FOUND"))?;
            let client = self.ensure_client().await?;
            client
                .invoke(&tl::functions::messages::ViewSponsoredMessage { random_id })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    #[cfg(feature = "sponsored-messages")]
    fn click_sponsored_message(
        &self,
        chat_id: i64,
        message_id: i64,
        is_media_click: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let random_id = self
                .peers
                .lock()
                .unwrap()
                .sponsored_random_ids
                .get(&(chat_id, message_id))
                .cloned()
                .ok_or_else(|| ClientError::new(400, "SPONSORED_MESSAGE_NOT_FOUND"))?;
            let client = self.ensure_client().await?;
            client
                .invoke(&tl::functions::messages::ClickSponsoredMessage {
                    media: is_media_click,
                    fullscreen: false,
                    random_id,
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    fn download_file_chunk(
        &self,
        file_id: i32,
        offset: i64,
        limit: usize,
    ) -> BoxFuture<'_, Result<FileChunk, ClientError>> {
        Box::pin(async move {
            let reg = self
                .peers
                .lock()
                .unwrap()
                .files
                .get(&file_id)
                .cloned()
                .ok_or_else(|| ClientError::new(404, "FILE_LOCATION_NOT_REGISTERED"))?;
            let client = self.ensure_client().await?;
            // Telegram requires `limit` to be a power-of-two multiple of 4096, <= 512 KiB.
            let chunk_limit = (limit as i32).clamp(4096, 512 * 1024);
            let req = tl::functions::upload::GetFile {
                precise: true,
                cdn_supported: false,
                location: reg.location,
                offset,
                limit: chunk_limit,
            };
            let resp = client
                .invoke_in_dc(reg.dc_id, &req)
                .await
                .map_err(map_invocation_error)?;
            match resp {
                tl::enums::upload::File::File(f) => {
                    let eof = f.bytes.len() < chunk_limit as usize
                        || (reg.total_size > 0 && offset + f.bytes.len() as i64 >= reg.total_size);
                    Ok(FileChunk {
                        bytes: f.bytes,
                        total_size: reg.total_size,
                        eof,
                    })
                }
                tl::enums::upload::File::CdnRedirect(_) => {
                    Err(ClientError::new(501, "CDN_REDIRECT_UNSUPPORTED"))
                }
            }
        })
    }

    fn refresh_file_reference(&self, file_id: i32) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let reg = self
                .peers
                .lock()
                .unwrap()
                .files
                .get(&file_id)
                .cloned()
                .ok_or_else(|| ClientError::new(404, "FILE_LOCATION_NOT_REGISTERED"))?;
            let client = self.ensure_client().await?;
            let id = vec![tl::enums::InputMessage::Id(tl::types::InputMessageId {
                id: reg.message_id,
            })];
            let resp = if let Some(channel) = self.resolve_input_channel(reg.chat_id) {
                client
                    .invoke(&tl::functions::channels::GetMessages { channel, id })
                    .await
                    .map_err(map_invocation_error)?
            } else {
                client
                    .invoke(&tl::functions::messages::GetMessages { id })
                    .await
                    .map_err(map_invocation_error)?
            };
            let _ = extract_messages(resp, reg.chat_id, self);
            Ok(())
        })
    }
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

fn random_i64() -> i64 {
    let mut bytes = [0u8; 8];
    let _ = getrandom::fill(&mut bytes);
    i64::from_le_bytes(bytes)
}

fn channel_to_bot_api_id(channel_id: i64) -> i64 {
    -1_000_000_000_000 - channel_id
}

fn bot_api_channel_id(chat_id: i64) -> Option<i64> {
    if chat_id <= -1_000_000_000_000 {
        Some(-1_000_000_000_000 - chat_id)
    } else {
        None
    }
}

fn peer_to_chat_id(peer: &tl::enums::Peer) -> i64 {
    match peer {
        tl::enums::Peer::User(u) => u.user_id,
        tl::enums::Peer::Chat(c) => -c.chat_id,
        tl::enums::Peer::Channel(ch) => channel_to_bot_api_id(ch.channel_id),
    }
}

fn topic_top_msg_id(topic: MessageTopicRef) -> i32 {
    match topic {
        MessageTopicRef::Forum(id) => id,
    }
}

fn build_input_reply_to(to: &Destination) -> Option<tl::enums::InputReplyTo> {
    let reply_to_msg_id = to.reply_to.map(|id| id as i32);
    let top_msg_id = to.topic.map(topic_top_msg_id);
    if reply_to_msg_id.is_none() && top_msg_id.is_none() {
        return None;
    }
    Some(tl::enums::InputReplyTo::Message(
        tl::types::InputReplyToMessage {
            reply_to_msg_id: reply_to_msg_id.or(top_msg_id).unwrap_or(0),
            top_msg_id,
            reply_to_peer_id: None,
            quote_text: None,
            quote_entities: None,
            quote_offset: None,
            quote_rich: None,
            monoforum_peer_id: None,
            todo_item_id: None,
            poll_option: None,
        },
    ))
}

fn user_enum_from_tl(user: &tl::enums::User) -> UserRecord {
    match user {
        tl::enums::User::User(u) => user_from_tl(u),
        tl::enums::User::Empty(e) => UserRecord {
            id: e.id,
            ..UserRecord::default()
        },
    }
}

fn user_from_tl(u: &tl::types::User) -> UserRecord {
    let mut active_usernames = Vec::new();
    if let Some(ref primary) = u.username
        && !primary.is_empty()
    {
        active_usernames.push(primary.clone());
    }
    if let Some(ref list) = u.usernames {
        for tl::enums::Username::Username(item) in list {
            if item.active && !active_usernames.contains(&item.username) {
                active_usernames.push(item.username.clone());
            }
        }
    }
    let status = match &u.status {
        Some(tl::enums::UserStatus::Online(o)) => UserStatusKind::Online { expires: o.expires },
        Some(tl::enums::UserStatus::Offline(o)) => UserStatusKind::Offline {
            was_online: o.was_online,
        },
        Some(tl::enums::UserStatus::Recently(_)) => UserStatusKind::Recently,
        Some(tl::enums::UserStatus::LastWeek(_)) => UserStatusKind::LastWeek,
        Some(tl::enums::UserStatus::LastMonth(_)) => UserStatusKind::LastMonth,
        _ => UserStatusKind::Empty,
    };
    let kind = if u.deleted {
        UserKind::Deleted
    } else if u.bot {
        UserKind::Bot
    } else {
        UserKind::Regular
    };
    UserRecord {
        id: u.id,
        first_name: u.first_name.clone().unwrap_or_default(),
        last_name: u.last_name.clone().unwrap_or_default(),
        editable_username: u.username.clone().unwrap_or_default(),
        active_usernames,
        phone_number: u.phone.clone().unwrap_or_default(),
        status,
        kind,
    }
}

fn message_from_tl(
    msg: &tl::enums::Message,
    fallback_chat_id: Option<i64>,
) -> Option<(i64, MessageEntry)> {
    match msg {
        tl::enums::Message::Message(m) => {
            let chat_id = fallback_chat_id.unwrap_or_else(|| peer_to_chat_id(&m.peer_id));
            let sender = match &m.from_id {
                Some(tl::enums::Peer::User(u)) => TdMessageSender::User(u.user_id),
                Some(peer) => TdMessageSender::Chat(peer_to_chat_id(peer)),
                None => {
                    if chat_id > 0 {
                        TdMessageSender::User(chat_id)
                    } else {
                        TdMessageSender::Chat(chat_id)
                    }
                }
            };
            let mut entry = MessageEntry::plain(i64::from(m.id), sender, &m.message, m.date);
            entry.set_is_edited(m.edit_date.is_some());
            entry.set_is_pinned(m.pinned);
            entry.set_can_be_forwarded(!m.noforwards);
            if let Some(tl::enums::MessageReplyHeader::Header(rh)) = &m.reply_to
                && let Some(reply_id) = rh.reply_to_msg_id
            {
                entry.set_reply_to(Some(TdMessageReplyTo::Message(TdMessageReplyToMessage {
                    chat_id,
                    message_id: i64::from(reply_id),
                })));
            }
            if let Some(tl::enums::MessageFwdHeader::Header(fwd)) = &m.fwd_from {
                let origin = if let Some(ref peer) = fwd.from_id {
                    match peer {
                        tl::enums::Peer::User(u) => Some(ForwardOrigin::User(u.user_id)),
                        tl::enums::Peer::Chat(c) => Some(ForwardOrigin::Chat {
                            chat_id: -c.chat_id,
                            signature: fwd.post_author.clone().unwrap_or_default(),
                        }),
                        tl::enums::Peer::Channel(ch) => Some(ForwardOrigin::Channel {
                            chat_id: channel_to_bot_api_id(ch.channel_id),
                            signature: fwd.post_author.clone().unwrap_or_default(),
                        }),
                    }
                } else {
                    fwd.from_name.clone().map(ForwardOrigin::HiddenUser)
                };
                entry = entry.with_forward_origin(origin);
            }
            if let Some(tl::enums::MessageReactions::Reactions(rx)) = &m.reactions {
                let reactions = rx
                    .results
                    .iter()
                    .filter_map(|tl::enums::ReactionCount::Count(rc)| match &rc.reaction {
                        tl::enums::Reaction::Emoji(e) => Some(Reaction {
                            emoji: e.emoticon.clone(),
                            count: rc.count,
                            chosen: rc.chosen_order.is_some(),
                        }),
                        _ => None,
                    })
                    .collect();
                entry.set_reactions(reactions);
            }
            Some((chat_id, entry))
        }
        tl::enums::Message::Service(s) => {
            let chat_id = fallback_chat_id.unwrap_or_else(|| peer_to_chat_id(&s.peer_id));
            let sender = match &s.from_id {
                Some(tl::enums::Peer::User(u)) => TdMessageSender::User(u.user_id),
                Some(peer) => TdMessageSender::Chat(peer_to_chat_id(peer)),
                None => TdMessageSender::Chat(chat_id),
            };
            Some((
                chat_id,
                MessageEntry::plain(i64::from(s.id), sender, "[service]", s.date),
            ))
        }
        tl::enums::Message::Empty(_) => None,
    }
}

fn extract_messages(
    resp: tl::enums::messages::Messages,
    chat_id: i64,
    transport: &GrammersTransport,
) -> Vec<MessageEntry> {
    let (messages, chats, users) = match resp {
        tl::enums::messages::Messages::Messages(m) => (m.messages, m.chats, m.users),
        tl::enums::messages::Messages::Slice(m) => (m.messages, m.chats, m.users),
        tl::enums::messages::Messages::ChannelMessages(m) => (m.messages, m.chats, m.users),
        tl::enums::messages::Messages::NotModified(_) => return Vec::new(),
    };
    transport.remember_users(&users);
    transport.remember_chats(&chats);
    messages
        .iter()
        .filter_map(|m| message_from_tl(m, Some(chat_id)).map(|(_, e)| e))
        .collect()
}

fn extract_global_messages(
    resp: tl::enums::messages::Messages,
    transport: &GrammersTransport,
) -> Vec<(i64, MessageEntry)> {
    let (messages, chats, users) = match resp {
        tl::enums::messages::Messages::Messages(m) => (m.messages, m.chats, m.users),
        tl::enums::messages::Messages::Slice(m) => (m.messages, m.chats, m.users),
        tl::enums::messages::Messages::ChannelMessages(m) => (m.messages, m.chats, m.users),
        tl::enums::messages::Messages::NotModified(_) => return Vec::new(),
    };
    transport.remember_users(&users);
    transport.remember_chats(&chats);
    messages
        .iter()
        .filter_map(|m| message_from_tl(m, None))
        .collect()
}

fn extract_sent_message_id(updates: &tl::enums::Updates) -> Option<i64> {
    match updates {
        tl::enums::Updates::UpdateShortSentMessage(u) => Some(i64::from(u.id)),
        tl::enums::Updates::Updates(u) => u.updates.iter().find_map(|upd| match upd {
            tl::enums::Update::MessageId(m) => Some(i64::from(m.id)),
            tl::enums::Update::NewMessage(m) => match &m.message {
                tl::enums::Message::Message(inner) => Some(i64::from(inner.id)),
                _ => None,
            },
            tl::enums::Update::NewChannelMessage(m) => match &m.message {
                tl::enums::Message::Message(inner) => Some(i64::from(inner.id)),
                _ => None,
            },
            _ => None,
        }),
        _ => None,
    }
}

fn privacy_key_for_setting(setting: PrivacySetting) -> tl::enums::InputPrivacyKey {
    match setting {
        PrivacySetting::LastSeen => tl::enums::InputPrivacyKey::StatusTimestamp,
        PrivacySetting::ProfilePhoto => tl::enums::InputPrivacyKey::ProfilePhoto,
        PrivacySetting::PhoneNumber => tl::enums::InputPrivacyKey::PhoneNumber,
        PrivacySetting::FindByPhoneNumber => tl::enums::InputPrivacyKey::AddedByPhone,
        PrivacySetting::ForwardedMessages => tl::enums::InputPrivacyKey::Forwards,
        PrivacySetting::Calls => tl::enums::InputPrivacyKey::PhoneCall,
        PrivacySetting::ChatInvites => tl::enums::InputPrivacyKey::ChatInvite,
        PrivacySetting::Bio => tl::enums::InputPrivacyKey::About,
        PrivacySetting::Birthday => tl::enums::InputPrivacyKey::Birthday,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use grammers_mtsender::RpcError;

    #[test]
    fn proxy_to_url_formats_socks5_http_and_mtproto() {
        assert_eq!(
            proxy_to_url(&Proxy {
                server: "127.0.0.1".into(),
                port: 1080,
                kind: ProxyKind::Socks5 {
                    username: "user@name".into(),
                    password: "p:w/d".into(),
                },
            }),
            "socks5://user%40name:p%3Aw%2Fd@127.0.0.1:1080"
        );
        assert_eq!(
            proxy_to_url(&Proxy {
                server: "proxy.example.com".into(),
                port: 8080,
                kind: ProxyKind::Http {
                    username: String::new(),
                    password: String::new(),
                    http_only: false,
                },
            }),
            "http://proxy.example.com:8080"
        );
        assert_eq!(
            proxy_to_url(&Proxy {
                server: "::1".into(),
                port: 443,
                kind: ProxyKind::Mtproto {
                    secret: "dd0123456789abcdef0123456789abcdef".into(),
                },
            }),
            "mtproto://dd0123456789abcdef0123456789abcdef@[::1]:443"
        );
    }

    #[test]
    fn map_invocation_error_preserves_flood_wait_value() {
        let err = map_invocation_error(InvocationError::Rpc(RpcError {
            code: 420,
            name: "FLOOD_WAIT".into(),
            value: Some(42),
            caused_by: None,
        }));
        assert_eq!(err.code, 420);
        assert_eq!(err.message, "FLOOD_WAIT_42");
    }

    #[tokio::test]
    async fn engine_session_adapter_persists_encrypted_auth_key() {
        let db = EngineDb::memory();
        let enc_key = Zeroizing::new("super-secret-keychain-key".to_owned());
        let adapter = EngineSessionAdapter::new(db.clone(), enc_key.clone(), true);

        // Test DC 2 endpoint is seeded to official test DC.
        let dc2 = adapter.dc_option(2).unwrap().unwrap();
        assert_eq!(
            dc2.ipv4,
            SocketAddrV4::new(Ipv4Addr::new(149, 154, 167, 40), 443)
        );

        // Saving a DcOption with auth_key persists it encrypted into EngineDb.
        let mut updated = dc2;
        updated.auth_key = Some([0xAB; 256]);
        adapter.set_dc_option(&updated).await.unwrap();

        let loaded = db.load_auth_key(2, &enc_key).await.unwrap().unwrap();
        assert_eq!(loaded.as_slice(), &[0xAB; 256]);
        // Wrong encryption key must fail decryption.
        assert!(db.load_auth_key(2, "wrong-key").await.is_err());
    }

    #[test]
    fn tl_user_and_message_conversions_preserve_flags() {
        let tl_user = tl::types::User {
            is_self: true,
            contact: false,
            mutual_contact: false,
            deleted: false,
            bot: false,
            bot_chat_history: false,
            bot_nochats: false,
            verified: false,
            restricted: false,
            min: false,
            bot_inline_geo: false,
            support: false,
            scam: false,
            apply_min_photo: false,
            fake: false,
            bot_attach_menu: false,
            premium: false,
            attach_menu_enabled: false,
            bot_can_edit: false,
            close_friend: false,
            stories_hidden: false,
            stories_unavailable: false,
            contact_require_premium: false,
            bot_business: false,
            bot_has_main_app: false,
            bot_forum_view: false,
            bot_forum_can_manage_topics: false,
            bot_can_manage_bots: false,
            bot_guestchat: false,
            bot_guard: false,
            bot_forum_sidebar: false,
            id: 42,
            access_hash: Some(99),
            first_name: Some("Alice".into()),
            last_name: Some("Liddell".into()),
            username: Some("alice".into()),
            phone: Some("+15550001".into()),
            photo: None,
            status: Some(tl::enums::UserStatus::Online(tl::types::UserStatusOnline {
                expires: 1700000000,
            })),
            bot_info_version: None,
            restriction_reason: None,
            bot_inline_placeholder: None,
            lang_code: None,
            emoji_status: None,
            usernames: None,
            stories_max_id: None,
            color: None,
            profile_color: None,
            bot_active_users: None,
            bot_verification_icon: None,
            send_paid_messages_stars: None,
            linked_community_id: None,
        };
        let u = user_from_tl(&tl_user);
        assert_eq!(u.id, 42);
        assert_eq!(u.full_name(), "Alice Liddell");
        assert!(u.status.is_online());
        assert_eq!(u.active_usernames, vec!["alice"]);
    }

    #[test]
    #[ignore = "performance benchmark; run with cargo test -p tgrs-engine --release --all-features -- bench_grammers_pipeline --ignored --nocapture"]
    fn bench_grammers_pipeline() {
        use grammers_tl_types::{Deserializable, Serializable};
        use std::time::Instant;
        use tgrs_core::open_chat::OpenChatMessageStore;

        const N: usize = 1_000;
        let msgs: Vec<tl::enums::Message> = (1..=N as i32)
            .map(|i| {
                tl::enums::Message::Message(tl::types::Message {
                    out: false,
                    mentioned: false,
                    media_unread: false,
                    silent: false,
                    post: false,
                    from_scheduled: false,
                    legacy: false,
                    edit_hide: false,
                    pinned: false,
                    noforwards: false,
                    invert_media: false,
                    offline: false,
                    video_processing_pending: false,
                    paid_suggested_post_stars: false,
                    paid_suggested_post_ton: false,
                    id: i,
                    from_id: Some(tl::enums::Peer::User(tl::types::PeerUser { user_id: 42 })),
                    from_boosts_applied: None,
                    from_rank: None,
                    peer_id: tl::enums::Peer::User(tl::types::PeerUser { user_id: 100 }),
                    saved_peer_id: None,
                    fwd_from: None,
                    via_bot_id: None,
                    via_business_bot_id: None,
                    guestchat_via_from: None,
                    reply_to: None,
                    date: 1_700_000_000 + i,
                    message: format!(
                        "Hello from Telegram benchmark message #{i} - checking wire serialization, model conversion, and store ingestion"
                    ),
                    media: None,
                    reply_markup: None,
                    entities: None,
                    views: None,
                    forwards: None,
                    replies: None,
                    edit_date: None,
                    post_author: None,
                    grouped_id: None,
                    reactions: None,
                    restriction_reason: None,
                    ttl_period: None,
                    quick_reply_shortcut_id: None,
                    effect: None,
                    factcheck: None,
                    report_delivery_until_date: None,
                    paid_message_stars: None,
                    suggested_post: None,
                    schedule_repeat_period: None,
                    summary_from_language: None,
                    rich_message: None,
                })
            })
            .collect();

        // 1. Binary TL encode
        let t0 = Instant::now();
        let encoded: Vec<Vec<u8>> = msgs.iter().map(Serializable::to_bytes).collect();
        let encode_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let total_bytes: usize = encoded.iter().map(Vec::len).sum();

        // 2. Binary TL decode
        let t1 = Instant::now();
        let decoded: Vec<tl::enums::Message> = encoded
            .iter()
            .map(|b| tl::enums::Message::from_bytes(b).unwrap())
            .collect();
        let decode_ms = t1.elapsed().as_secs_f64() * 1000.0;

        // 3. Model conversion (TL Message -> MessageEntry)
        let t2 = Instant::now();
        let entries: Vec<MessageEntry> = decoded
            .iter()
            .filter_map(|m| message_from_tl(m, Some(100)).map(|(_, e)| e))
            .collect();
        let convert_ms = t2.elapsed().as_secs_f64() * 1000.0;

        // 4. OpenChat insertion
        let t3 = Instant::now();
        let mut open = OpenChatMessageStore::new();
        open.insert_messages(entries);
        let store_ms = t3.elapsed().as_secs_f64() * 1000.0;
        assert!(!open.is_empty());

        println!(
            "BENCH grammers ({N} msgs): avg_wire_bytes={} encode={encode_ms:.3}ms decode={decode_ms:.3}ms convert={convert_ms:.3}ms store={store_ms:.3}ms total={:.3}ms",
            total_bytes / N,
            encode_ms + decode_ms + convert_ms + store_ms
        );
    }
}
