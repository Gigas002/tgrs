//! Live MTProto transport adapter backed by our independent `grammers` workspace.
//!
//! Bridges `tgrs-engine`'s [`MtprotoTransport`] contract to `grammers-client`,
//! `grammers-mtsender`, `grammers-session`, and `grammers-tl-types`, storing
//! generated MTProto authorization keys encrypted-at-rest in [`EngineDb`].

use std::collections::HashMap;
#[cfg(feature = "cdn")]
use std::collections::HashSet;
use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddrV4, SocketAddrV6};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use grammers_client::client::{
    ChatAvailableReactions, InlineResultKind as GrammersInlineKind, PasswordToken, ReactionKind,
    classify_inline_result, merge_chosen_reactions,
};
use grammers_client::parsers::entities::{EntityKind, decode_entities, parse_telegram_markdown};
use grammers_client::{Client as GrammersClient, SignInError};
#[cfg(feature = "cdn")]
use grammers_mtsender::{AuthenticationError, RsaKey};
use grammers_mtsender::{
    ConnectionParams, FileConnection, InvocationError, SenderPool, SenderPoolFatHandle,
    SenderPoolHandle, UpdatesReceiver,
};
use grammers_session::storages::{MemorySession, MemorySessionError};
use grammers_session::types::{
    ChannelState, DcOption, PeerAuth, PeerId, PeerInfo, PeerKind,
    UpdateState as SessionUpdateState, UpdatesState,
};
use grammers_session::{BoxFuture as SessionBoxFuture, Session};
use grammers_tl_types as tl;
use tgrs_i18n::t;
use tokio::sync::Mutex as AsyncMutex;
use zeroize::Zeroizing;

use tgrs_core::client::{ClientParams, CodeSent, LoginDetails, Proxy, ProxyKind};
#[cfg(feature = "sponsored-messages")]
use tgrs_core::model::SponsoredMessage;
use tgrs_core::model::{
    Audience, BasicGroupFullRecord, BasicGroupMemberRecord, BasicGroupRecord, BlockedSender,
    ChatPeerKind, ChatPosition, ChatRecord, ChatSettings, ClientError, Destination, DeviceKind,
    EntityTarget, ForwardOrigin, InlineBotResult, InlineQueryResponse, InlineResultKind,
    LinkPreview, Media, MediaFile, MediaKind, MessageContentType, MessageEntry, MessageTopicRef,
    NotificationOption, NotificationScope, NotificationSettings, NotificationTarget,
    OtherPrivacyRule, PrivacyRules, PrivacySetting, PrivacySettings, ProfileChange, Reaction,
    ReportOption, ReportStep, ScopeSettings, SendAs, SessionEntry, SharedMediaFilter, StickerEntry,
    StickerSetEntry, SupergroupFullRecord, SupergroupRecord, TdChatList, TdMessageReplyTo,
    TdMessageReplyToMessage, TdMessageSender, TextLine, TextSpan, TextStyle, TopicEntry,
    UserFullRecord, UserKind, UserRecord, UserStatusKind, session::join_non_empty,
};

use crate::db::{ChannelStreamState, EngineDb, StreamState, UpdateState};
use crate::updates::EngineUpdate;

use super::{AuthChallenge, BoxFuture, FileChunk, LoadedProfile, MtprotoTransport};

mod updates;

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
    encryption_key: Arc<Mutex<Zeroizing<String>>>,
    /// `access_hash` of the channels seen, without which their missed updates can't be asked for.
    channel_hashes: Mutex<HashMap<i64, i64>>,
}

impl fmt::Debug for EngineSessionAdapter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let encrypted = !self.encryption_key.lock().unwrap().is_empty();
        f.debug_struct("EngineSessionAdapter")
            .field("encrypted", &encrypted)
            .finish_non_exhaustive()
    }
}

impl EngineSessionAdapter {
    /// Creates a new session adapter; seeds official Telegram test DCs when `use_test_dc` is true.
    pub fn new(db: EngineDb, encryption_key: Zeroizing<String>, use_test_dc: bool) -> Self {
        Self::with_shared_key(db, Arc::new(Mutex::new(encryption_key)), use_test_dc)
    }

    /// Creates a session adapter sharing `encryption_key` with [`crate::client::Client`] so
    /// key rotation immediately applies to newly negotiated DC keys.
    pub fn with_shared_key(
        db: EngineDb,
        encryption_key: Arc<Mutex<Zeroizing<String>>>,
        use_test_dc: bool,
    ) -> Self {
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
                channel_hashes: Mutex::default(),
            };
        }
        Self {
            memory,
            db,
            encryption_key,
            channel_hashes: Mutex::default(),
        }
    }

    /// Takes up receiving updates where the last run stopped. False if there is no such place.
    pub async fn restore_updates_state(&self) -> Result<bool, ClientError> {
        let error = |err: MemorySessionError| ClientError::new(500, err.to_string());
        if self.memory.updates_state().await.map_err(error)?.pts != 0 {
            return Ok(true);
        }
        let saved = self.db.load_stream_state().await?;
        // Signing out leaves an empty one
        let Some(saved) = saved.filter(|saved| saved.pts != 0) else {
            return Ok(false);
        };
        let channels = saved.channels.iter();
        let hashes = channels
            .clone()
            .filter_map(|c| Some((c.id, c.access_hash?)));
        self.channel_hashes.lock().unwrap().extend(hashes);
        let state = UpdatesState {
            pts: saved.pts,
            qts: saved.qts,
            date: saved.date,
            seq: saved.seq,
            channels: channels
                .map(|c| ChannelState {
                    id: c.id,
                    pts: c.pts,
                })
                .collect(),
        };
        let state = SessionUpdateState::All(state);
        self.memory.set_update_state(state).await.map_err(error)?;
        Ok(true)
    }

    /// Remembers the `access_hash` of a channel or supergroup.
    fn remember_channel(&self, id: i64, access_hash: i64) {
        self.channel_hashes.lock().unwrap().insert(id, access_hash);
    }

    fn channel(&self, peer: PeerId) -> Option<PeerInfo> {
        if peer.kind() != PeerKind::Channel {
            return None;
        }
        let id = peer.bare_id()?;
        let hash = *self.channel_hashes.lock().unwrap().get(&id)?;
        Some(PeerInfo::Channel {
            id,
            auth: Some(PeerAuth::from_hash(hash)),
            kind: None,
        })
    }

    /// Seeds a decrypted 256-byte MTProto auth key into `dc_id`'s cached [`DcOption`].
    /// When `set_home` is true, also updates the session's `home_dc_id` to `dc_id`.
    pub async fn seed_auth_key_ex(
        &self,
        dc_id: i32,
        auth_key: &[u8],
        set_home: bool,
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
        if set_home {
            self.memory.set_home_dc_id(dc_id).await?;
        }
        Ok(())
    }

    /// Seeds a decrypted 256-byte MTProto auth key into `dc_id` and marks it as home DC.
    pub async fn seed_auth_key(
        &self,
        dc_id: i32,
        auth_key: &[u8],
    ) -> Result<(), EngineSessionError> {
        self.seed_auth_key_ex(dc_id, auth_key, true).await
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
                let current_key = self.encryption_key.lock().unwrap().clone();
                // Only write if the DB does not already hold an encrypted key while our copy is
                // still empty.
                let should_write = !current_key.is_empty()
                    || !self.db.has_encrypted_auth_keys().await.unwrap_or(false);
                if should_write {
                    let now = unix_now();
                    self.db
                        .save_auth_key(dc_option.id, &current_key, &auth_key, now)
                        .await
                        .map_err(|e| EngineSessionError(e.to_string()))?;
                }
            }
            Ok(())
        })
    }

    fn peer(&self, peer: PeerId) -> SessionBoxFuture<'_, Result<Option<PeerInfo>, Self::Error>> {
        Box::pin(async move {
            match self.channel(peer) {
                Some(channel) => Ok(Some(channel)),
                None => Ok(self.memory.peer(peer).await?),
            }
        })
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
            let state = self.memory.updates_state().await?;
            let saved = {
                let hashes = self.channel_hashes.lock().unwrap();
                let channel = |c: &ChannelState| ChannelStreamState {
                    id: c.id,
                    pts: c.pts,
                    access_hash: hashes.get(&c.id).copied(),
                };
                StreamState {
                    pts: state.pts,
                    qts: state.qts,
                    date: state.date,
                    seq: state.seq,
                    channels: state.channels.iter().map(channel).collect(),
                }
            };
            self.db
                .save_stream_state(&saved)
                .await
                .map_err(|e| EngineSessionError(e.to_string()))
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

#[derive(Clone, Debug)]
struct DialogCursor {
    offset_date: i32,
    offset_id: i32,
    offset_peer: tl::enums::InputPeer,
    exhausted: bool,
}

impl Default for DialogCursor {
    fn default() -> Self {
        Self {
            offset_date: 0,
            offset_id: 0,
            offset_peer: tl::enums::InputPeer::Empty,
            exhausted: false,
        }
    }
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
    /// Stable string key -> assigned positive `file_id`.
    file_ids: HashMap<String, i32>,
    /// Per-list pagination cursor for `messages.getDialogs` (>100 chats).
    dialog_cursors: HashMap<TdChatList, DialogCursor>,
    /// Basic group summaries discovered during the last `get_dialogs` call.
    discovered_basic_groups: Vec<BasicGroupRecord>,
    /// Supergroup/channel summaries (including `is_forum`) discovered during `get_dialogs`.
    discovered_supergroups: Vec<SupergroupRecord>,
    /// `sticker_set_id -> access_hash` populated by `get_sticker_sets`.
    sticker_set_hashes: HashMap<i64, i64>,
    /// `sticker_doc_id -> InputDocument` for real `send_sticker` media sends.
    sticker_docs: HashMap<i64, tl::types::InputDocument>,
    /// Cached global active emoji reactions from `messages.getAvailableReactions`.
    global_reactions: Vec<String>,
    /// `(chat_id, msg_id) -> own chosen reactions` so per-emoji unreact preserves others.
    chosen_reactions: HashMap<(i64, i64), Vec<ReactionKind>>,
    /// Client-side notification overrides for options without dedicated MTProto flags
    /// (`Mentions` and `PinnedMessages`), keyed by `(target, option)`.
    local_notify_overrides: HashMap<(NotificationTarget, NotificationOption), bool>,
}

impl PeerCache {
    fn register_file(&mut self, key: &str, reg: RegisteredFile) -> i32 {
        let id = if let Some(&existing) = self.file_ids.get(key) {
            existing
        } else {
            // Deterministic positive i32 via FNV-1a 64-bit hash so cached files survive restarts.
            let mut h: u64 = 0xcbf2_9ce4_8422_2325;
            for b in key.as_bytes() {
                h ^= u64::from(*b);
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
            let mut candidate = ((h as i32) & 0x7fff_ffff).max(1);
            while self.files.contains_key(&candidate) {
                candidate = if candidate == i32::MAX {
                    1
                } else {
                    candidate + 1
                };
            }
            self.file_ids.insert(key.to_owned(), candidate);
            candidate
        };
        self.files.insert(id, reg);
        id
    }
}

struct ActivePool {
    client: GrammersClient,
    handle: SenderPoolFatHandle,
    #[cfg(feature = "cdn")]
    cdn_dcs_with_keys: Arc<AsyncMutex<HashSet<i32>>>,
}

#[derive(Clone)]
struct PoolRef {
    client: GrammersClient,
    handle: SenderPoolHandle,
    #[cfg(feature = "cdn")]
    cdn_dcs_with_keys: Arc<AsyncMutex<HashSet<i32>>>,
}

impl ActivePool {
    fn as_ref(&self) -> PoolRef {
        PoolRef {
            client: self.client.clone(),
            handle: self.handle.thin.clone(),
            #[cfg(feature = "cdn")]
            cdn_dcs_with_keys: Arc::clone(&self.cdn_dcs_with_keys),
        }
    }
}

/// Number of dedicated file-download connections maintained by `grammers`.
const DOWNLOAD_CONNECTION_LANES: usize = 2;

/// Maps a registered file ID onto one of `grammers`'s dedicated download connections
/// so concurrent transfers spread across lanes while chunks of one file stay ordered.
fn file_download_connection(file_id: i32) -> FileConnection {
    FileConnection::Download((file_id.unsigned_abs() as usize) % DOWNLOAD_CONNECTION_LANES)
}

impl Drop for ActivePool {
    fn drop(&mut self) {
        self.handle.quit();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EmailAuthKind {
    /// `SentCodeType::SetUpEmailRequired`: verify new email via `account.sendVerifyEmailCode` + `account.verifyEmail`.
    Setup,
    /// `SentCodeType::EmailCode`: complete sign-in via `auth.signIn { email_verification: Some(..) }`.
    LoginCode,
}

#[derive(Clone)]
struct PendingLogin {
    phone: String,
    phone_code_hash: String,
    sent: CodeSent,
    email_auth: Option<EmailAuthKind>,
}

/// What the screens tell of the code that was sent.
fn code_sent(code: &tl::types::auth::SentCode) -> CodeSent {
    use tl::enums::auth::{CodeType, SentCodeType as Type};
    let length = match &code.r#type {
        Type::App(sent) => sent.length,
        Type::Sms(sent) => sent.length,
        Type::Call(sent) => sent.length,
        Type::MissedCall(sent) => sent.length,
        Type::EmailCode(sent) => sent.length,
        Type::FragmentSms(sent) => sent.length,
        Type::FirebaseSms(sent) => sent.length,
        // Not made of digits
        _ => 0,
    };
    let calls = matches!(code.next_type, Some(CodeType::Call));
    CodeSent {
        length: usize::try_from(length).unwrap_or_default(),
        by_app: matches!(code.r#type, Type::App(_)),
        call_after: calls.then(|| {
            let after = code.timeout.and_then(|after| u32::try_from(after).ok());
            after.unwrap_or(60)
        }),
    }
}

/// Live MTProto transport implementing [`MtprotoTransport`] via our `grammers` fork.
pub struct GrammersTransport {
    params: ClientParams,
    session: Arc<EngineSessionAdapter>,
    pool: AsyncMutex<Option<ActivePool>>,
    pending_login: Mutex<Option<PendingLogin>>,
    password_token: Mutex<Option<PasswordToken>>,
    peers: Mutex<PeerCache>,
    my_user_id: AtomicI64,
    /// The updates of a new pool, until they are listened to.
    incoming: Mutex<Option<updates::Incoming>>,
    receiver: AsyncMutex<Option<UpdatesReceiver>>,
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
        let enc_key = Arc::new(Mutex::new(Zeroizing::new(
            params.database_encryption_key.clone(),
        )));
        Self::with_shared_key(params, db, enc_key)
    }

    /// Creates a live `grammers` transport sharing `encryption_key` with [`crate::client::Client`].
    pub fn with_shared_key(
        params: ClientParams,
        db: EngineDb,
        encryption_key: Arc<Mutex<Zeroizing<String>>>,
    ) -> Self {
        let session = Arc::new(EngineSessionAdapter::with_shared_key(
            db,
            encryption_key,
            params.use_test_dc,
        ));
        Self {
            params,
            session,
            pool: AsyncMutex::new(None),
            pending_login: Mutex::new(None),
            password_token: Mutex::new(None),
            peers: Mutex::new(PeerCache::default()),
            my_user_id: AtomicI64::new(0),
            incoming: Mutex::new(None),
            receiver: AsyncMutex::new(None),
        }
    }

    fn my_user_id(&self) -> i64 {
        self.my_user_id.load(Ordering::Acquire)
    }

    fn set_my_user_id(&self, id: i64) {
        if id != 0 {
            self.my_user_id.store(id, Ordering::Release);
        }
    }

    fn infer_notification_scope(&self, chat_id: i64) -> NotificationScope {
        if chat_id > 0 {
            NotificationScope::PrivateChats
        } else if self.resolve_input_channel(chat_id).is_some() {
            NotificationScope::Channels
        } else {
            NotificationScope::Groups
        }
    }

    /// The step after Telegram sent a code to `phone`, or let the user in without one.
    async fn code_requested(
        &self,
        client: &GrammersClient,
        phone: String,
        sent: tl::enums::auth::SentCode,
    ) -> Result<AuthChallenge, ClientError> {
        match sent {
            tl::enums::auth::SentCode::Code(code) => {
                let (challenge, email_auth) = auth_challenge_for_sent_code(&code.r#type);
                *self.pending_login.lock().unwrap() = Some(PendingLogin {
                    phone,
                    sent: code_sent(&code),
                    phone_code_hash: code.phone_code_hash,
                    email_auth,
                });
                Ok(challenge)
            }
            tl::enums::auth::SentCode::Success(success) => {
                tracing::info!("auth.sendCode returned immediate authorization");
                match success.authorization {
                    tl::enums::auth::Authorization::Authorization(auth) => {
                        self.finish_authorization(client, auth).await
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
    }

    async fn ensure_pool(&self) -> Result<PoolRef, ClientError> {
        let mut guard = self.pool.lock().await;
        if let Some(active) = guard.as_ref() {
            return Ok(active.as_ref());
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

        let SenderPool {
            runner,
            handle,
            updates,
        } = SenderPool::with_configuration(Arc::clone(&self.session), self.params.api_id, conn);
        *self.incoming.lock().unwrap() = Some(updates::Incoming {
            handle: handle.thin.clone(),
            session: Arc::clone(&handle.session),
            updates,
        });
        let client = GrammersClient::new(handle.clone());
        drop(tokio::spawn(runner.run()));

        let active = ActivePool {
            client,
            handle,
            #[cfg(feature = "cdn")]
            cdn_dcs_with_keys: Arc::new(AsyncMutex::new(HashSet::new())),
        };
        let pool_ref = active.as_ref();
        *guard = Some(active);
        Ok(pool_ref)
    }

    async fn ensure_client(&self) -> Result<GrammersClient, ClientError> {
        Ok(self.ensure_pool().await?.client)
    }

    fn register_file(&self, key: &str, reg: RegisteredFile) -> MediaFile {
        let size = reg.total_size;
        let id = self.peers.lock().unwrap().register_file(key, reg);
        MediaFile {
            id,
            local_path: String::new(),
            is_downloaded: false,
            size,
        }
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

    fn resolve_input_user(&self, user_id: i64) -> tl::enums::InputUser {
        let me = self.my_user_id.load(Ordering::Relaxed);
        if me != 0 && user_id == me {
            return tl::enums::InputUser::UserSelf;
        }
        let access_hash = self
            .peers
            .lock()
            .unwrap()
            .user_hashes
            .get(&user_id)
            .copied()
            .unwrap_or(0);
        tl::enums::InputUser::User(tl::types::InputUser {
            user_id,
            access_hash,
        })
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
        let mut records = Vec::with_capacity(users.len());
        let mut photo_inputs = Vec::new();
        {
            let mut cache = self.peers.lock().unwrap();
            for user in users {
                if let tl::enums::User::User(u) = user {
                    if u.is_self {
                        self.set_my_user_id(u.id);
                    }
                    let idx = records.len();
                    records.push(user_from_tl(u));
                    if let Some(tl::enums::UserProfilePhoto::Photo(p)) = &u.photo {
                        let hash = u
                            .access_hash
                            .or_else(|| cache.user_hashes.get(&u.id).copied())
                            .unwrap_or(0);
                        photo_inputs.push((idx, u.id, hash, p.dc_id, p.photo_id));
                    }
                    // The hash of a `min` user isn't valid everywhere
                    if u.min && cache.user_hashes.contains_key(&u.id) {
                        continue;
                    }
                    let hash = u.access_hash.unwrap_or(0);
                    cache.user_hashes.insert(u.id, hash);
                    cache.input_peers.insert(
                        u.id,
                        tl::enums::InputPeer::User(tl::types::InputPeerUser {
                            user_id: u.id,
                            access_hash: hash,
                        }),
                    );
                }
            }
        }
        for (idx, user_id, access_hash, dc_id, photo_id) in photo_inputs {
            let peer = tl::enums::InputPeer::User(tl::types::InputPeerUser {
                user_id,
                access_hash,
            });
            let key = format!("avatar:u:{user_id}:{photo_id}");
            let file = self.register_file(
                &key,
                RegisteredFile {
                    dc_id,
                    location: tl::enums::InputFileLocation::InputPeerPhotoFileLocation(
                        tl::types::InputPeerPhotoFileLocation {
                            big: false,
                            peer,
                            photo_id,
                        },
                    ),
                    total_size: 0,
                    chat_id: user_id,
                    message_id: 0,
                },
            );
            records[idx].photo = Some(file);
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
                    if ch.min && cache.input_channels.contains_key(&chat_id) {
                        continue;
                    }
                    let hash = ch.access_hash.unwrap_or(0);
                    if !ch.min {
                        self.session.remember_channel(ch.id, hash);
                    }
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
        self.finish_authorized_user(client, auth.user).await
    }

    async fn finish_authorized_user(
        &self,
        client: &GrammersClient,
        user_enum: tl::enums::User,
    ) -> Result<AuthChallenge, ClientError> {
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
            let _ = self.start_updates_at(&state).await;
        }
        let record = user_enum_from_tl(&user_enum);
        self.set_my_user_id(record.id);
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
        self.set_my_user_id(user.id);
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
            // Seed any other persisted DC keys (e.g. for multi-DC media/avatar downloads)
            // before setting the account's home DC key.
            if let Ok(dcs) = self.session.db.list_auth_key_dcs().await {
                let current_key = self.session.encryption_key.lock().unwrap().clone();
                for other_dc in dcs {
                    if other_dc != dc_id
                        && let Ok(Some(key)) =
                            self.session.db.load_auth_key(other_dc, &current_key).await
                        && key.len() == 256
                    {
                        let _ = self.session.seed_auth_key_ex(other_dc, &key, false).await;
                    }
                }
            }
            let mut seeded = false;
            if let Some(key) = existing_key
                && key.len() == 256
            {
                let _ = self.session.seed_auth_key_ex(dc_id, key, true).await;
                seeded = true;
            } else {
                let _ = self.session.set_home_dc_id(dc_id).await;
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

            self.code_requested(&client, phone, sent).await
        })
    }

    fn resend_login_code(&self) -> BoxFuture<'_, Result<AuthChallenge, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let pending = self.pending_login.lock().unwrap().clone();
            let pending = pending.ok_or_else(|| ClientError::new(400, "LOGIN_TOKEN_MISSING"))?;
            let request = tl::functions::auth::ResendCode {
                phone_number: pending.phone.clone(),
                phone_code_hash: pending.phone_code_hash,
                reason: None,
            };
            let sent = client
                .invoke(&request)
                .await
                .map_err(map_invocation_error)?;
            self.code_requested(&client, pending.phone, sent).await
        })
    }

    fn login_details(&self) -> LoginDetails {
        let pending = self.pending_login.lock().unwrap();
        let password = self.password_token.lock().unwrap();
        let hint = password.as_ref().and_then(PasswordToken::hint);
        LoginDetails {
            code: pending.as_ref().map(|pending| pending.sent.clone()),
            password_hint: hint.filter(|hint| !hint.is_empty()).map(str::to_owned),
            ..LoginDetails::default()
        }
    }

    fn login_country(&self) -> BoxFuture<'_, Option<String>> {
        Box::pin(async move {
            let client = self.ensure_client().await.ok()?;
            let nearest = client.invoke(&tl::functions::help::GetNearestDc {}).await;
            let tl::enums::NearestDc::Dc(nearest) = nearest.ok()?;
            Some(nearest.country)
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
        email: &'a str,
    ) -> BoxFuture<'a, Result<AuthChallenge, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let pending = self
                .pending_login
                .lock()
                .unwrap()
                .clone()
                .ok_or_else(|| ClientError::new(400, "LOGIN_TOKEN_MISSING"))?;
            let purpose = tl::enums::EmailVerifyPurpose::LoginSetup(
                tl::types::EmailVerifyPurposeLoginSetup {
                    phone_number: pending.phone.clone(),
                    phone_code_hash: pending.phone_code_hash.clone(),
                },
            );
            let tl::enums::account::SentEmailCode::Code(sent) = client
                .invoke(&tl::functions::account::SendVerifyEmailCode {
                    purpose,
                    email: email.trim().to_owned(),
                })
                .await
                .map_err(map_invocation_error)?;
            if let Some(slot) = self.pending_login.lock().unwrap().as_mut() {
                slot.email_auth = Some(EmailAuthKind::Setup);
                slot.sent = CodeSent {
                    length: usize::try_from(sent.length).unwrap_or(0),
                    by_app: false,
                    ..CodeSent::default()
                };
            }
            Ok(AuthChallenge::NeedEmailCode)
        })
    }

    fn submit_email_code<'a>(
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
            let verification =
                tl::enums::EmailVerification::Code(tl::types::EmailVerificationCode {
                    code: trimmed,
                });

            if pending.email_auth == Some(EmailAuthKind::LoginCode) {
                let req = tl::functions::auth::SignIn {
                    phone_number: pending.phone.clone(),
                    phone_code_hash: pending.phone_code_hash.clone(),
                    phone_code: None,
                    email_verification: Some(verification),
                };
                return match client.invoke(&req).await {
                    Ok(tl::enums::auth::Authorization::Authorization(auth)) => {
                        *self.pending_login.lock().unwrap() = None;
                        self.finish_authorization(&client, auth).await
                    }
                    Ok(tl::enums::auth::Authorization::SignUpRequired(_)) => {
                        Ok(AuthChallenge::NeedRegistration)
                    }
                    Err(InvocationError::Rpc(ref rpc)) if rpc.name == "SESSION_PASSWORD_NEEDED" => {
                        let tl::enums::account::Password::Password(pw) = client
                            .invoke(&tl::functions::account::GetPassword {})
                            .await
                            .map_err(map_invocation_error)?;
                        *self.password_token.lock().unwrap() = Some(PasswordToken::new(pw));
                        Ok(AuthChallenge::NeedPassword)
                    }
                    Err(err) => Err(map_invocation_error(err)),
                };
            }

            let purpose = tl::enums::EmailVerifyPurpose::LoginSetup(
                tl::types::EmailVerifyPurposeLoginSetup {
                    phone_number: pending.phone.clone(),
                    phone_code_hash: pending.phone_code_hash.clone(),
                },
            );
            let verified = client
                .invoke(&tl::functions::account::VerifyEmail {
                    purpose,
                    verification,
                })
                .await
                .map_err(map_invocation_error)?;
            match verified {
                tl::enums::account::EmailVerified::Login(login) => {
                    self.code_requested(&client, pending.phone, login.sent_code)
                        .await
                }
                tl::enums::account::EmailVerified::Verified(_) => Ok(AuthChallenge::NeedCode),
            }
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
                Ok(user) => self.finish_authorized_user(&client, user.raw).await,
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
            // Another account may sign in, with updates of its own
            *self.receiver.lock().await = None;
            *self.pool.lock().await = None;
            self.peers.lock().unwrap().dialog_cursors.clear();
            let nowhere = SessionUpdateState::All(UpdatesState::default());
            self.session
                .set_update_state(nowhere)
                .await
                .map_err(|err| ClientError::new(500, err.to_string()))
        })
    }

    fn get_me(&self) -> BoxFuture<'_, Result<UserRecord, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let me = client.get_me().await.map_err(map_invocation_error)?;
            let record = user_enum_from_tl(&me.raw);
            self.set_my_user_id(record.id);
            Ok(record)
        })
    }

    fn get_dialogs(
        &self,
        chat_list: TdChatList,
        limit: i32,
    ) -> BoxFuture<'_, Result<(Vec<ChatRecord>, Vec<UserRecord>), ClientError>> {
        Box::pin(async move {
            let cursor = self
                .peers
                .lock()
                .unwrap()
                .dialog_cursors
                .get(&chat_list)
                .cloned()
                .unwrap_or_default();
            if cursor.exhausted {
                return Ok((Vec::new(), Vec::new()));
            }
            let client = self.ensure_client().await?;
            let folder_id = match chat_list {
                TdChatList::Main => Some(0),
                TdChatList::Archive => Some(1),
                TdChatList::Folder(id) => Some(id),
            };
            let req = tl::functions::messages::GetDialogs {
                exclude_pinned: cursor.offset_id != 0,
                folder_id,
                offset_date: cursor.offset_date,
                offset_id: cursor.offset_id,
                offset_peer: cursor.offset_peer,
                limit: limit.clamp(1, 100),
                hash: 0,
            };
            let resp = client.invoke(&req).await.map_err(map_invocation_error)?;
            let (is_slice, dialogs, messages, chats, users) = match resp {
                tl::enums::messages::Dialogs::Dialogs(d) => {
                    (false, d.dialogs, d.messages, d.chats, d.users)
                }
                tl::enums::messages::Dialogs::Slice(d) => {
                    (true, d.dialogs, d.messages, d.chats, d.users)
                }
                tl::enums::messages::Dialogs::NotModified(_) => {
                    self.peers
                        .lock()
                        .unwrap()
                        .dialog_cursors
                        .entry(chat_list)
                        .or_default()
                        .exhausted = true;
                    return Ok((Vec::new(), Vec::new()));
                }
            };

            let user_records = self.remember_users(&users);
            self.remember_chats(&chats);

            // Populate BasicGroupRecord and SupergroupRecord (including `is_forum`) upfront
            // so the UI immediately detects forum chats before `load_profile` is called.
            {
                let mut cache = self.peers.lock().unwrap();
                for c in &chats {
                    match c {
                        tl::enums::Chat::Chat(g) => {
                            cache.discovered_basic_groups.push(BasicGroupRecord {
                                id: g.id,
                                member_count: g.participants_count,
                            });
                        }
                        tl::enums::Chat::Channel(ch) => {
                            cache.discovered_supergroups.push(supergroup_record_from_tl(
                                ch,
                                ch.participants_count.unwrap_or(0),
                            ));
                        }
                        _ => {}
                    }
                }
            }

            let user_by_id: HashMap<i64, &UserRecord> =
                user_records.iter().map(|u| (u.id, u)).collect();
            let mut chat_photos: HashMap<i64, MediaFile> = HashMap::new();
            for u in &users {
                if let tl::enums::User::User(user) = u
                    && let Some(tl::enums::UserProfilePhoto::Photo(p)) = &user.photo
                {
                    let peer = tl::enums::InputPeer::User(tl::types::InputPeerUser {
                        user_id: user.id,
                        access_hash: user.access_hash.unwrap_or(0),
                    });
                    let key = format!("avatar:u:{}:{}", user.id, p.photo_id);
                    let file = self.register_file(
                        &key,
                        RegisteredFile {
                            dc_id: p.dc_id,
                            location: tl::enums::InputFileLocation::InputPeerPhotoFileLocation(
                                tl::types::InputPeerPhotoFileLocation {
                                    big: false,
                                    peer,
                                    photo_id: p.photo_id,
                                },
                            ),
                            total_size: 0,
                            chat_id: user.id,
                            message_id: 0,
                        },
                    );
                    chat_photos.insert(user.id, file);
                }
            }
            let mut chat_meta: HashMap<i64, (String, ChatPeerKind)> = HashMap::new();
            for c in &chats {
                match c {
                    tl::enums::Chat::Chat(g) => {
                        let cid = -g.id;
                        chat_meta.insert(
                            cid,
                            (g.title.clone(), ChatPeerKind::BasicGroup { group_id: g.id }),
                        );
                        if let tl::enums::ChatPhoto::Photo(p) = &g.photo {
                            let peer = tl::enums::InputPeer::Chat(tl::types::InputPeerChat {
                                chat_id: g.id,
                            });
                            let key = format!("avatar:g:{}:{}", g.id, p.photo_id);
                            let file = self.register_file(
                                &key,
                                RegisteredFile {
                                    dc_id: p.dc_id,
                                    location:
                                        tl::enums::InputFileLocation::InputPeerPhotoFileLocation(
                                            tl::types::InputPeerPhotoFileLocation {
                                                big: false,
                                                peer,
                                                photo_id: p.photo_id,
                                            },
                                        ),
                                    total_size: 0,
                                    chat_id: cid,
                                    message_id: 0,
                                },
                            );
                            chat_photos.insert(cid, file);
                        }
                    }
                    tl::enums::Chat::Channel(ch) => {
                        let cid = channel_to_bot_api_id(ch.id);
                        chat_meta.insert(
                            cid,
                            (
                                ch.title.clone(),
                                ChatPeerKind::Supergroup {
                                    group_id: ch.id,
                                    is_channel: ch.broadcast,
                                },
                            ),
                        );
                        if let tl::enums::ChatPhoto::Photo(p) = &ch.photo {
                            let peer = tl::enums::InputPeer::Channel(tl::types::InputPeerChannel {
                                channel_id: ch.id,
                                access_hash: ch.access_hash.unwrap_or(0),
                            });
                            let key = format!("avatar:c:{}:{}", ch.id, p.photo_id);
                            let file = self.register_file(
                                &key,
                                RegisteredFile {
                                    dc_id: p.dc_id,
                                    location:
                                        tl::enums::InputFileLocation::InputPeerPhotoFileLocation(
                                            tl::types::InputPeerPhotoFileLocation {
                                                big: false,
                                                peer,
                                                photo_id: p.photo_id,
                                            },
                                        ),
                                    total_size: 0,
                                    chat_id: cid,
                                    message_id: 0,
                                },
                            );
                            chat_photos.insert(cid, file);
                        }
                    }
                    _ => {}
                }
            }

            let mut msg_by_key: HashMap<(i64, i32), MessageEntry> = HashMap::new();
            for m in &messages {
                if let Some((cid, entry)) = message_from_tl(m, None, Some(self)) {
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
                        tl::enums::PeerNotifySettings::Settings(ref s) => is_muted(s),
                    };
                    let draft = match d.draft {
                        Some(tl::enums::DraftMessage::Message(dm)) => dm.message,
                        _ => String::new(),
                    };
                    let actual_list = match d.folder_id {
                        Some(1) => TdChatList::Archive,
                        Some(0) => TdChatList::Main,
                        Some(id) => TdChatList::Folder(id),
                        None => chat_list,
                    };
                    out_chats.push(ChatRecord {
                        id: chat_id,
                        title,
                        peer,
                        photo: chat_photos.get(&chat_id).cloned(),
                        last_message,
                        positions: vec![ChatPosition {
                            list: actual_list,
                            order: if d.pinned {
                                (1i64 << 40) + (1_000_000 - idx as i64).max(1)
                            } else {
                                order
                            },
                            is_pinned: d.pinned,
                        }],
                        last_read_inbox_message_id: i64::from(d.read_inbox_max_id),
                        last_read_outbox_message_id: i64::from(d.read_outbox_max_id),
                        unread_count: d.unread_count,
                        unread_mention_count: d.unread_mentions_count,
                        unread_reaction_count: d.unread_reactions_count,
                        is_marked_as_unread: d.unread_mark,
                        is_muted,
                        is_blocked: false,
                        can_be_deleted_only_for_self: true,
                        can_be_deleted_for_all_users: matches!(peer, ChatPeerKind::Private { .. }),
                        draft,
                    });
                }
            }

            let next_cursor = compute_next_dialog_cursor(is_slice, &out_chats, |cid| {
                self.resolve_input_peer(cid)
            });
            self.peers
                .lock()
                .unwrap()
                .dialog_cursors
                .insert(chat_list, next_cursor);

            Ok((out_chats, user_records))
        })
    }

    fn drain_discovered_groups(&self) -> (Vec<BasicGroupRecord>, Vec<SupergroupRecord>) {
        let mut cache = self.peers.lock().unwrap();
        (
            std::mem::take(&mut cache.discovered_basic_groups),
            std::mem::take(&mut cache.discovered_supergroups),
        )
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
                        if let Some((chat_id, message)) = message_from_tl(m, None, Some(self)) {
                            events.push(EngineUpdate::NewMessage {
                                chat_id,
                                topic: None,
                                message,
                                // `Client::sync_difference` advances `applier` to `next` after
                                // applying the full batch, so individual entries must not claim
                                // `next.pts` (which would cause entries 2..N to be dropped).
                                pts: None,
                                pts_count: 0,
                                silent: false,
                                chat_order: None,
                            });
                        }
                    }
                    events.extend(self.convert(d.other_updates, &d.users, &d.chats));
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
                        if let Some((chat_id, message)) = message_from_tl(m, None, Some(self)) {
                            events.push(EngineUpdate::NewMessage {
                                chat_id,
                                topic: None,
                                message,
                                pts: None,
                                pts_count: 0,
                                silent: false,
                                chat_order: None,
                            });
                        }
                    }
                    events.extend(self.convert(d.other_updates, &d.users, &d.chats));
                }
                tl::enums::updates::Difference::TooLong(t) => {
                    next.pts = t.pts;
                }
            }
            Ok((next, events))
        })
    }

    fn next_updates(&self) -> BoxFuture<'_, Result<Vec<EngineUpdate>, ClientError>> {
        Box::pin(self.next_batch())
    }

    fn confirm_updates(&self) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(self.confirm_batch())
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
            let (plain, entities) = parse_outgoing_markdown(&text);
            let req = tl::functions::messages::SendMessage {
                no_webpage: to.link_preview.is_disabled,
                silent: to.silent,
                background: false,
                clear_draft: true,
                noforwards: false,
                update_stickersets_order: false,
                invert_media: to.link_preview.show_above_text,
                allow_paid_floodskip: false,
                peer: self.resolve_input_peer(to.chat_id),
                reply_to,
                message: plain.clone(),
                random_id: random_i64(),
                reply_markup: None,
                entities: entities.clone(),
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
            let id = extract_sent_message_id(&updates).unwrap_or_else(next_fallback_message_id);
            let lines = format_tl_entities(&plain, entities.as_deref());
            Ok(MessageEntry::from_parts(
                id,
                TdMessageSender::User(self.my_user_id()),
                if lines.is_empty() {
                    vec![vec![TextSpan::plain("")]]
                } else {
                    lines
                },
                MessageContentType::Text,
                None,
                None,
                unix_now() as i32,
                false,
                false,
                Vec::new(),
                true,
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
            let groups = tgrs_core::model::send_groups(&file_paths, send_as);
            let (plain_caption, caption_entities) = parse_outgoing_markdown(&caption);
            let caption_lines = format_tl_entities(&plain_caption, caption_entities.as_deref());
            let mut sent = Vec::with_capacity(file_paths.len());
            let mut caption_used = false;

            for group in groups {
                if group.len() == 1 {
                    let path = &group[0];
                    let as_photo =
                        send_as == SendAs::Photos && tgrs_core::model::is_photo(path.as_str());
                    let uploaded = client
                        .upload_file(path)
                        .await
                        .map_err(|e| ClientError::new(500, e.to_string()))?;
                    let media =
                        build_uploaded_input_media(path, uploaded, as_photo, to.media_spoiler);
                    let (msg_text, msg_entities, msg_lines) = if !caption_used {
                        caption_used = true;
                        (
                            plain_caption.clone(),
                            caption_entities.clone(),
                            caption_lines.clone(),
                        )
                    } else {
                        (String::new(), None, Vec::new())
                    };
                    let updates = client
                        .invoke(&tl::functions::messages::SendMedia {
                            silent: to.silent,
                            background: false,
                            clear_draft: true,
                            noforwards: false,
                            update_stickersets_order: false,
                            invert_media: false,
                            allow_paid_floodskip: false,
                            peer: peer.clone(),
                            reply_to: build_input_reply_to(&to),
                            media,
                            message: msg_text,
                            random_id: random_i64(),
                            reply_markup: None,
                            entities: msg_entities,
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
                    let id =
                        extract_sent_message_id(&updates).unwrap_or_else(next_fallback_message_id);
                    sent.push(MessageEntry::from_parts(
                        id,
                        TdMessageSender::User(self.my_user_id()),
                        if msg_lines.is_empty() {
                            vec![vec![TextSpan::plain("")]]
                        } else {
                            msg_lines
                        },
                        MessageContentType::Text,
                        None,
                        None,
                        unix_now() as i32,
                        false,
                        false,
                        Vec::new(),
                        true,
                    ));
                } else {
                    let mut random_ids = Vec::with_capacity(group.len());
                    let mut multi_media = Vec::with_capacity(group.len());
                    let mut item_lines = Vec::with_capacity(group.len());

                    for path in &group {
                        let as_photo =
                            send_as == SendAs::Photos && tgrs_core::model::is_photo(path.as_str());
                        let uploaded = client
                            .upload_file(path)
                            .await
                            .map_err(|e| ClientError::new(500, e.to_string()))?;
                        let raw_uploaded =
                            build_uploaded_input_media(path, uploaded, as_photo, to.media_spoiler);
                        // Telegram's `messages.sendMultiMedia` expects uploaded media to be
                        // promoted via `messages.uploadMedia` first.
                        let uploaded_msg_media = client
                            .invoke(&tl::functions::messages::UploadMedia {
                                business_connection_id: None,
                                peer: peer.clone(),
                                media: raw_uploaded.clone(),
                            })
                            .await
                            .map_err(map_invocation_error)?;
                        let resolved_media =
                            grammers_client::media::Media::from_raw(uploaded_msg_media)
                                .and_then(|m| m.to_raw_input_media())
                                .unwrap_or(raw_uploaded);

                        let (msg_text, msg_entities, lines) = if !caption_used {
                            caption_used = true;
                            (
                                plain_caption.clone(),
                                caption_entities.clone(),
                                caption_lines.clone(),
                            )
                        } else {
                            (String::new(), None, Vec::new())
                        };
                        let rid = random_i64();
                        random_ids.push(rid);
                        item_lines.push(lines);
                        multi_media.push(tl::enums::InputSingleMedia::Media(
                            tl::types::InputSingleMedia {
                                media: resolved_media,
                                random_id: rid,
                                message: msg_text,
                                entities: msg_entities,
                            },
                        ));
                    }

                    let updates = client
                        .invoke(&tl::functions::messages::SendMultiMedia {
                            silent: to.silent,
                            background: false,
                            clear_draft: true,
                            noforwards: false,
                            update_stickersets_order: false,
                            invert_media: false,
                            allow_paid_floodskip: false,
                            peer: peer.clone(),
                            reply_to: build_input_reply_to(&to),
                            multi_media,
                            schedule_date: None,
                            send_as: None,
                            quick_reply_shortcut: None,
                            effect: None,
                            allow_paid_stars: None,
                        })
                        .await
                        .map_err(map_invocation_error)?;
                    let ids = extract_sent_message_ids(&updates, &random_ids);
                    let now = unix_now() as i32;
                    for (id_opt, lines) in ids.into_iter().zip(item_lines) {
                        sent.push(MessageEntry::from_parts(
                            id_opt.unwrap_or_else(next_fallback_message_id),
                            TdMessageSender::User(self.my_user_id()),
                            if lines.is_empty() {
                                vec![vec![TextSpan::plain("")]]
                            } else {
                                lines
                            },
                            MessageContentType::Text,
                            None,
                            None,
                            now,
                            false,
                            false,
                            Vec::new(),
                            true,
                        ));
                    }
                }
            }
            Ok(sent)
        })
    }

    fn send_sticker(
        &self,
        to: Destination,
        sticker: StickerEntry,
    ) -> BoxFuture<'_, Result<MessageEntry, ClientError>> {
        Box::pin(async move {
            let cached_doc = self
                .peers
                .lock()
                .unwrap()
                .sticker_docs
                .get(&sticker.id)
                .cloned();
            let Some(input_doc) = cached_doc else {
                return self.send_message(to, sticker.emoji).await;
            };
            let client = self.ensure_client().await?;
            let media = tl::enums::InputMedia::Document(tl::types::InputMediaDocument {
                spoiler: false,
                id: tl::enums::InputDocument::Document(input_doc),
                video_cover: None,
                video_timestamp: None,
                ttl_seconds: None,
                query: None,
            });
            let updates = client
                .invoke(&tl::functions::messages::SendMedia {
                    silent: to.silent,
                    background: false,
                    clear_draft: true,
                    noforwards: false,
                    update_stickersets_order: false,
                    invert_media: false,
                    allow_paid_floodskip: false,
                    peer: self.resolve_input_peer(to.chat_id),
                    reply_to: build_input_reply_to(&to),
                    media,
                    message: String::new(),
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
            let id = extract_sent_message_id(&updates).unwrap_or_else(next_fallback_message_id);
            Ok(MessageEntry::plain(
                id,
                TdMessageSender::User(self.my_user_id()),
                &sticker.emoji,
                unix_now() as i32,
            ))
        })
    }

    fn edit_message(
        &self,
        chat_id: i64,
        message_id: i64,
        text: String,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let (plain, entities) = parse_outgoing_markdown(&text);
            client
                .invoke(&tl::functions::messages::EditMessage {
                    no_webpage: false,
                    invert_media: false,
                    peer: self.resolve_input_peer(chat_id),
                    id: message_id as i32,
                    message: Some(plain),
                    media: None,
                    reply_markup: None,
                    entities,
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

    fn edit_message_media(
        &self,
        chat_id: i64,
        message_id: i64,
        path: String,
        send_as: SendAs,
        caption: String,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let as_photo = send_as == SendAs::Photos && tgrs_core::model::is_photo(path.as_str());
            let uploaded = client
                .upload_file(&path)
                .await
                .map_err(|e| ClientError::new(500, e.to_string()))?;
            let media = build_uploaded_input_media(&path, uploaded, as_photo, false);
            let (plain, entities) = parse_outgoing_markdown(&caption);
            client
                .invoke(&tl::functions::messages::EditMessage {
                    no_webpage: false,
                    invert_media: false,
                    peer: self.resolve_input_peer(chat_id),
                    id: message_id as i32,
                    message: Some(plain),
                    media: Some(media),
                    reply_markup: None,
                    entities,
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
        options: tgrs_core::model::ForwardOptions,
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
                    drop_author: options.send_copy,
                    drop_media_captions: options.drop_captions,
                    noforwards: false,
                    allow_paid_floodskip: false,
                    from_ephemeral: false,
                    from_peer: self.resolve_input_peer(from_chat_id),
                    id,
                    random_id,
                    to_peer: self.resolve_input_peer(chat_id),
                    top_msg_id: options.topic.map(topic_top_msg_id),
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
            if let Some(comment) = options.comment.filter(|c| !c.trim().is_empty()) {
                let dest = Destination {
                    chat_id,
                    topic: options.topic,
                    ..Destination::default()
                };
                self.send_message(dest, comment).await?;
            }
            // Matches TDLib's contract: returns the number of messages that could not be forwarded.
            Ok(0)
        })
    }

    fn set_pinned(
        &self,
        chat_id: i64,
        message_id: i64,
        pinned: bool,
        options: tgrs_core::model::PinOptions,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            client
                .invoke(&tl::functions::messages::UpdatePinnedMessage {
                    silent: options.silent,
                    unpin: !pinned,
                    pm_oneside: options.only_for_self,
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
            let peer = self.resolve_input_peer(chat_id);
            let top_msg_id = topic.map(topic_top_msg_id);
            let mut out = Vec::new();
            let mut offset_id = 0i32;

            // Paginate pinned messages (>50) up to 20 pages / 2000 messages.
            for _ in 0..20 {
                let resp = client
                    .invoke(&tl::functions::messages::Search {
                        peer: peer.clone(),
                        q: String::new(),
                        from_id: None,
                        saved_peer_id: None,
                        saved_reaction: None,
                        top_msg_id,
                        filter: tl::enums::MessagesFilter::InputMessagesFilterPinned,
                        min_date: 0,
                        max_date: 0,
                        offset_id,
                        add_offset: 0,
                        limit: 100,
                        max_id: 0,
                        min_id: 0,
                        hash: 0,
                    })
                    .await
                    .map_err(map_invocation_error)?;
                let page = extract_messages(resp, chat_id, self);
                if page.is_empty() {
                    break;
                }
                let page_len = page.len();
                let lowest_id = page.iter().map(|m| m.id() as i32).min().unwrap_or(0);
                out.extend(page);
                if page_len < 100 || lowest_id <= 1 || lowest_id == offset_id {
                    break;
                }
                offset_id = lowest_id;
            }
            Ok(out)
        })
    }

    fn available_reactions(
        &self,
        chat_id: i64,
        _message_id: i64,
    ) -> BoxFuture<'_, Result<Vec<String>, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let mut global = self.peers.lock().unwrap().global_reactions.clone();
            if global.is_empty()
                && let Ok(list) = client.available_reactions().await
            {
                global = list
                    .into_iter()
                    .filter(|r| !r.inactive && !r.premium)
                    .map(|r| r.reaction)
                    .collect();
                if !global.is_empty() {
                    self.peers.lock().unwrap().global_reactions = global.clone();
                }
            }
            if global.is_empty() {
                global = vec![
                    "👍".into(),
                    "❤".into(),
                    "🔥".into(),
                    "😂".into(),
                    "😮".into(),
                    "😢".into(),
                ];
            }

            // Respect chat-level allowed reactions for channels/supergroups and basic groups.
            let chat_allowed: Option<ChatAvailableReactions> =
                if let Some(channel) = self.resolve_input_channel(chat_id) {
                    client
                        .invoke(&tl::functions::channels::GetFullChannel { channel })
                        .await
                        .ok()
                        .and_then(|tl::enums::messages::ChatFull::Full(f)| match f.full_chat {
                            tl::enums::ChatFull::ChannelFull(cf) => {
                                cf.available_reactions.map(ChatAvailableReactions::from)
                            }
                            _ => None,
                        })
                } else if chat_id < 0 {
                    client
                        .invoke(&tl::functions::messages::GetFullChat { chat_id: -chat_id })
                        .await
                        .ok()
                        .and_then(|tl::enums::messages::ChatFull::Full(f)| match f.full_chat {
                            tl::enums::ChatFull::Full(bf) => {
                                bf.available_reactions.map(ChatAvailableReactions::from)
                            }
                            _ => None,
                        })
                } else {
                    None
                };

            Ok(filter_chat_reactions(global, chat_allowed))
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
            let current = self
                .peers
                .lock()
                .unwrap()
                .chosen_reactions
                .get(&(chat_id, message_id))
                .cloned()
                .unwrap_or_default();
            let target = ReactionKind::Emoji(emoji);
            let next = merge_chosen_reactions(&current, &target, add);
            let raw_list: Vec<tl::enums::Reaction> =
                next.iter().cloned().map(ReactionKind::into_raw).collect();
            client
                .invoke(&tl::functions::messages::SendReaction {
                    big: false,
                    add_to_recent: add,
                    peer: self.resolve_input_peer(chat_id),
                    msg_id: message_id as i32,
                    reaction: Some(raw_list),
                })
                .await
                .map_err(map_invocation_error)?;
            self.peers
                .lock()
                .unwrap()
                .chosen_reactions
                .insert((chat_id, message_id), next);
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
            let peer = self.resolve_input_peer(chat_id);
            client
                .invoke(&tl::functions::messages::MarkDialogUnread {
                    unread,
                    parent_peer: None,
                    peer: tl::enums::InputDialogPeer::Peer(tl::types::InputDialogPeer {
                        peer: peer.clone(),
                    }),
                })
                .await
                .map_err(map_invocation_error)?;
            if !unread {
                let _ = client
                    .invoke(&tl::functions::messages::ReadMentions {
                        peer,
                        top_msg_id: None,
                    })
                    .await;
            }
            Ok(())
        })
    }

    fn leave_chat(&self, chat_id: i64) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            match leave_target(chat_id, self.resolve_input_channel(chat_id)) {
                LeaveTarget::Channel(channel) => {
                    client
                        .invoke(&tl::functions::channels::LeaveChannel { channel })
                        .await
                        .map_err(map_invocation_error)?;
                }
                LeaveTarget::BasicGroup(raw_chat_id) => {
                    client
                        .invoke(&tl::functions::messages::DeleteChatUser {
                            revoke_history: false,
                            chat_id: raw_chat_id,
                            user_id: tl::enums::InputUser::UserSelf,
                        })
                        .await
                        .map_err(map_invocation_error)?;
                }
                LeaveTarget::PrivateChat => {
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
            }
            Ok(())
        })
    }

    fn delete_chat(&self, chat_id: i64) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            match leave_target(chat_id, self.resolve_input_channel(chat_id)) {
                LeaveTarget::Channel(channel) => {
                    client
                        .invoke(&tl::functions::channels::LeaveChannel { channel })
                        .await
                        .map_err(map_invocation_error)?;
                }
                LeaveTarget::BasicGroup(raw_chat_id) => {
                    let _ = client
                        .invoke(&tl::functions::messages::DeleteChatUser {
                            revoke_history: false,
                            chat_id: raw_chat_id,
                            user_id: tl::enums::InputUser::UserSelf,
                        })
                        .await;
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
                LeaveTarget::PrivateChat => {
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
            }
            Ok(())
        })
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
            let peer = self.resolve_input_peer(chat_id);
            let mut out = Vec::new();
            let mut offset_date = 0i32;
            let mut offset_id = 0i32;
            let mut offset_topic = 0i32;

            // Paginate through all forum topics (bounded to 20 pages / 2000 topics).
            for _ in 0..20 {
                let tl::enums::messages::ForumTopics::Topics(res) = client
                    .invoke(&tl::functions::messages::GetForumTopics {
                        peer: peer.clone(),
                        q: None,
                        icon_emoji_id: None,
                        closed: None,
                        offset_date,
                        offset_id,
                        offset_topic,
                        limit: 100,
                    })
                    .await
                    .map_err(map_invocation_error)?;
                self.remember_users(&res.users);
                self.remember_chats(&res.chats);
                let total_count = res.count.max(0) as usize;
                let (page_topics, next_cursor) = decode_forum_topics_page(chat_id, res, Some(self));
                if page_topics.is_empty() {
                    break;
                }
                out.extend(page_topics);
                if out.len() >= total_count {
                    break;
                }
                let Some((next_date, next_id, next_topic)) = next_cursor else {
                    break;
                };
                if (next_date, next_id, next_topic) == (offset_date, offset_id, offset_topic) {
                    break;
                }
                offset_date = next_date;
                offset_id = next_id;
                offset_topic = next_topic;
            }
            Ok(out)
        })
    }

    fn search_chat_messages(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
        query: String,
        filter: tgrs_core::model::ChatSearchFilter,
        limit: i32,
    ) -> BoxFuture<'_, Result<Vec<MessageEntry>, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let resp = client
                .invoke(&tl::functions::messages::Search {
                    peer: self.resolve_input_peer(chat_id),
                    q: query,
                    from_id: filter.sender_id.map(|id| self.resolve_input_peer(id)),
                    saved_peer_id: None,
                    saved_reaction: None,
                    top_msg_id: topic.map(topic_top_msg_id),
                    filter: tl::enums::MessagesFilter::InputMessagesFilterEmpty,
                    min_date: filter.min_date.unwrap_or(0),
                    max_date: filter.max_date.unwrap_or(0),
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
                .invoke(&tl::functions::messages::GetUnreadMentions {
                    peer: self.resolve_input_peer(chat_id),
                    top_msg_id: topic.map(topic_top_msg_id),
                    offset_id: 0,
                    add_offset: 0,
                    limit: 1,
                    max_id: 0,
                    min_id: 0,
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(extract_messages(resp, chat_id, self).into_iter().next())
        })
    }

    fn next_unread_reaction(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
    ) -> BoxFuture<'_, Result<Option<MessageEntry>, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let resp = client
                .invoke(&tl::functions::messages::GetUnreadReactions {
                    peer: self.resolve_input_peer(chat_id),
                    top_msg_id: topic.map(topic_top_msg_id),
                    saved_peer_id: None,
                    offset_id: 0,
                    add_offset: 0,
                    limit: 1,
                    max_id: 0,
                    min_id: 0,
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
                .map(|r| inline_bot_result_from_tl(r, chat_id, Some(self)))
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
                    silent: to.silent,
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
            let id = extract_sent_message_id(&updates).unwrap_or_else(next_fallback_message_id);
            Ok(MessageEntry::plain(
                id,
                TdMessageSender::User(self.my_user_id()),
                "",
                unix_now() as i32,
            ))
        })
    }

    fn get_sticker_sets(&self) -> BoxFuture<'_, Result<Vec<StickerSetEntry>, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let mut out = Vec::new();

            // Prepend recently used stickers if available (matches TDLib's `StickerSetEntry::RECENT`).
            if let Ok(tl::enums::messages::RecentStickers::Stickers(recent)) = client
                .invoke(&tl::functions::messages::GetRecentStickers {
                    attached: false,
                    hash: 0,
                })
                .await
            {
                let stickers: Vec<StickerEntry> = recent
                    .stickers
                    .iter()
                    .filter_map(|doc| match doc {
                        tl::enums::Document::Document(d) => {
                            Some(sticker_entry_from_doc(d, Some(self)))
                        }
                        tl::enums::Document::Empty(_) => None,
                    })
                    .collect();
                if !stickers.is_empty() {
                    out.push(StickerSetEntry::recent(stickers));
                }
            }

            let resp = client
                .invoke(&tl::functions::messages::GetAllStickers { hash: 0 })
                .await
                .map_err(map_invocation_error)?;
            let sets = match resp {
                tl::enums::messages::AllStickers::Stickers(s) => s.sets,
                tl::enums::messages::AllStickers::NotModified => Vec::new(),
            };
            {
                let mut cache = self.peers.lock().unwrap();
                for tl::enums::StickerSet::Set(s) in &sets {
                    cache.sticker_set_hashes.insert(s.id, s.access_hash);
                }
            }
            out.extend(
                sets.into_iter()
                    .map(|tl::enums::StickerSet::Set(s)| StickerSetEntry {
                        id: s.id,
                        title: s.title,
                        stickers: Vec::new(),
                        size: s.count.max(0) as usize,
                    }),
            );
            Ok(out)
        })
    }

    fn get_sticker_set(&self, set_id: i64) -> BoxFuture<'_, Result<StickerSetEntry, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            if set_id == StickerSetEntry::RECENT {
                let resp = client
                    .invoke(&tl::functions::messages::GetRecentStickers {
                        attached: false,
                        hash: 0,
                    })
                    .await
                    .map_err(map_invocation_error)?;
                let docs = match resp {
                    tl::enums::messages::RecentStickers::Stickers(r) => r.stickers,
                    tl::enums::messages::RecentStickers::NotModified => Vec::new(),
                };
                let stickers = docs
                    .iter()
                    .filter_map(|doc| match doc {
                        tl::enums::Document::Document(d) => {
                            Some(sticker_entry_from_doc(d, Some(self)))
                        }
                        tl::enums::Document::Empty(_) => None,
                    })
                    .collect();
                return Ok(StickerSetEntry::recent(stickers));
            }

            let mut access_hash = self
                .peers
                .lock()
                .unwrap()
                .sticker_set_hashes
                .get(&set_id)
                .copied();
            if access_hash.is_none()
                && let Ok(tl::enums::messages::AllStickers::Stickers(all)) = client
                    .invoke(&tl::functions::messages::GetAllStickers { hash: 0 })
                    .await
            {
                let mut cache = self.peers.lock().unwrap();
                for tl::enums::StickerSet::Set(s) in all.sets {
                    cache.sticker_set_hashes.insert(s.id, s.access_hash);
                }
                access_hash = cache.sticker_set_hashes.get(&set_id).copied();
            }

            let resp = client
                .invoke(&tl::functions::messages::GetStickerSet {
                    stickerset: tl::enums::InputStickerSet::Id(tl::types::InputStickerSetId {
                        id: set_id,
                        access_hash: access_hash.unwrap_or(0),
                    }),
                    hash: 0,
                })
                .await
                .map_err(map_invocation_error)?;
            match resp {
                tl::enums::messages::StickerSet::Set(s) => {
                    let tl::enums::StickerSet::Set(meta) = s.set;
                    let stickers: Vec<StickerEntry> = s
                        .documents
                        .iter()
                        .filter_map(|doc| match doc {
                            tl::enums::Document::Document(d) => {
                                Some(sticker_entry_from_doc(d, Some(self)))
                            }
                            tl::enums::Document::Empty(_) => None,
                        })
                        .collect();
                    let size = stickers.len().max(meta.count.max(0) as usize);
                    Ok(StickerSetEntry {
                        id: meta.id,
                        title: meta.title,
                        stickers,
                        size,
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
        chat_id: Option<i64>,
    ) -> BoxFuture<'_, Result<NotificationSettings, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let local = self.peers.lock().unwrap().local_notify_overrides.clone();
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
                let muted = is_muted(&s);
                let target = NotificationTarget::Scope(scope);
                scopes.push(ScopeSettings {
                    scope,
                    alerts: !muted,
                    preview: s.show_previews.unwrap_or(true),
                    mentions: local
                        .get(&(target, NotificationOption::Mentions))
                        .copied()
                        .unwrap_or(true),
                    pinned_messages: local
                        .get(&(target, NotificationOption::PinnedMessages))
                        .copied()
                        .unwrap_or(true),
                });
            }

            let chat = if let Some(cid) = chat_id {
                let peer = tl::enums::InputNotifyPeer::Peer(tl::types::InputNotifyPeer {
                    peer: self.resolve_input_peer(cid),
                });
                let tl::enums::PeerNotifySettings::Settings(s) = client
                    .invoke(&tl::functions::account::GetNotifySettings { peer })
                    .await
                    .map_err(map_invocation_error)?;
                let scope = self.infer_notification_scope(cid);
                let target = NotificationTarget::Chat(cid);
                Some(chat_settings_from_tl(
                    cid,
                    String::new(),
                    scope,
                    &s,
                    local.get(&(target, NotificationOption::Mentions)).copied(),
                    local
                        .get(&(target, NotificationOption::PinnedMessages))
                        .copied(),
                ))
            } else {
                None
            };

            Ok(NotificationSettings { scopes, chat })
        })
    }

    fn set_notification_option(
        &self,
        target: NotificationTarget,
        option: NotificationOption,
        value: Option<bool>,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            if matches!(
                option,
                NotificationOption::Mentions | NotificationOption::PinnedMessages
            ) {
                let mut cache = self.peers.lock().unwrap();
                match value {
                    Some(v) => {
                        cache.local_notify_overrides.insert((target, option), v);
                    }
                    None => {
                        cache.local_notify_overrides.remove(&(target, option));
                    }
                }
                return Ok(());
            }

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
            // Fetch existing settings first so changing one option preserves the other fields.
            let existing = client
                .invoke(&tl::functions::account::GetNotifySettings { peer: peer.clone() })
                .await
                .ok()
                .map(|tl::enums::PeerNotifySettings::Settings(s)| s);
            let settings = build_updated_notify_settings(existing.as_ref(), option, value);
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
            let mut rules = Vec::with_capacity(PrivacySetting::ALL.len());
            for setting in PrivacySetting::ALL {
                let tl::enums::account::PrivacyRules::Rules(resp) = client
                    .invoke(&tl::functions::account::GetPrivacy {
                        key: privacy_key_for_setting(setting),
                    })
                    .await
                    .map_err(map_invocation_error)?;
                // Remember exception peers so later `set_privacy_rules` calls have valid access hashes.
                self.remember_users(&resp.users);
                self.remember_chats(&resp.chats);
                rules.push((setting, privacy_rules_from_tl(&resp.rules)));
            }
            Ok(PrivacySettings {
                rules,
                show_read_date: !global.hide_read_marks,
            })
        })
    }

    fn set_privacy_rules(
        &self,
        setting: PrivacySetting,
        rules: PrivacyRules,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let key = privacy_key_for_setting(setting);
            let tl_rules = privacy_rules_to_tl(&rules, |uid| self.resolve_input_user(uid));
            let tl::enums::account::PrivacyRules::Rules(resp) = client
                .invoke(&tl::functions::account::SetPrivacy {
                    key,
                    rules: tl_rules,
                })
                .await
                .map_err(map_invocation_error)?;
            self.remember_users(&resp.users);
            self.remember_chats(&resp.chats);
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
            let mut out = Vec::new();
            let mut offset = 0i32;

            // Paginate blocked senders (>100) and resolve both user names and chat/channel titles.
            for _ in 0..50 {
                let resp = client
                    .invoke(&tl::functions::contacts::GetBlocked {
                        my_stories_from: false,
                        offset,
                        limit: 100,
                    })
                    .await
                    .map_err(map_invocation_error)?;
                let (is_slice, total_count, blocked, users, chats) = match resp {
                    tl::enums::contacts::Blocked::Blocked(b) => {
                        (false, b.blocked.len(), b.blocked, b.users, b.chats)
                    }
                    tl::enums::contacts::Blocked::Slice(b) => {
                        (true, b.count.max(0) as usize, b.blocked, b.users, b.chats)
                    }
                };
                if blocked.is_empty() {
                    break;
                }
                let page_len = blocked.len();
                let user_records = self.remember_users(&users);
                self.remember_chats(&chats);
                let names = blocked_peer_names(&user_records, &chats);
                for tl::enums::PeerBlocked::Blocked(b) in blocked {
                    let cid = peer_to_chat_id(&b.peer_id);
                    let sender = match b.peer_id {
                        tl::enums::Peer::User(u) => TdMessageSender::User(u.user_id),
                        _ => TdMessageSender::Chat(cid),
                    };
                    let name = names
                        .get(&cid)
                        .cloned()
                        .unwrap_or_else(|| format!("Peer {cid}"));
                    out.push(BlockedSender { sender, name });
                }
                offset += page_len as i32;
                if !is_slice || out.len() >= total_count || page_len < 100 {
                    break;
                }
            }
            Ok(out)
        })
    }

    fn report_chat<'a>(
        &'a self,
        chat_id: i64,
        option_id: &'a str,
        message_ids: Vec<i64>,
        text: &'a str,
    ) -> BoxFuture<'a, Result<ReportStep, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let option = decode_report_option(option_id)?;
            let has_messages = !message_ids.is_empty();
            let id: Vec<i32> = message_ids.into_iter().map(|i| i as i32).collect();
            let req = tl::functions::messages::Report {
                peer: self.resolve_input_peer(chat_id),
                id,
                option,
                message: text.to_owned(),
            };
            match client.invoke(&req).await {
                Ok(res) => Ok(report_step_from_tl(res)),
                Err(err) => {
                    let mapped = map_invocation_error(err);
                    if !has_messages && is_report_needs_messages_error(&mapped) {
                        Ok(ReportStep::NeedsMessages)
                    } else {
                        Err(mapped)
                    }
                }
            }
        })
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
                .map(|tl::enums::Authorization::Authorization(a)| session_entry_from_tl(a))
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
                let bot_description = uf
                    .bot_info
                    .as_ref()
                    .and_then(|tl::enums::BotInfo::Info(b)| b.description.clone())
                    .unwrap_or_default();
                let birthdate = uf.birthday.as_ref().map(format_tl_birthday);
                Ok(LoadedProfile {
                    user,
                    user_full: Some((
                        chat_id,
                        UserFullRecord {
                            bio: uf.about.unwrap_or_default(),
                            bot_description,
                            birthdate,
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
                let (description, member_count) = match full.full_chat {
                    tl::enums::ChatFull::ChannelFull(cf) => {
                        (cf.about, cf.participants_count.unwrap_or(0))
                    }
                    tl::enums::ChatFull::Full(bf) => (bf.about, 0),
                    tl::enums::ChatFull::CommunityFull(_) => (String::new(), 0),
                };
                let supergroup = full
                    .chats
                    .iter()
                    .find_map(|c| match c {
                        tl::enums::Chat::Channel(ch) if ch.id == group_id => {
                            Some(supergroup_record_from_tl(ch, member_count))
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| SupergroupRecord {
                        id: group_id,
                        member_count,
                        ..SupergroupRecord::default()
                    });
                Ok(LoadedProfile {
                    supergroup: Some(supergroup),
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
                self.remember_users(&full.users);
                self.remember_chats(&full.chats);
                let member_count = full
                    .chats
                    .iter()
                    .find_map(|c| match c {
                        tl::enums::Chat::Chat(g) if g.id == group_id => Some(g.participants_count),
                        _ => None,
                    })
                    .unwrap_or(0);
                let (description, members) = match full.full_chat {
                    tl::enums::ChatFull::Full(bf) => {
                        let members = basic_group_members_from_tl(&bf.participants);
                        (bf.about, members)
                    }
                    tl::enums::ChatFull::ChannelFull(cf) => (cf.about, Vec::new()),
                    tl::enums::ChatFull::CommunityFull(_) => (String::new(), Vec::new()),
                };
                let effective_count = if member_count > 0 {
                    member_count
                } else {
                    members.len() as i32
                };
                Ok(LoadedProfile {
                    basic_group: Some(BasicGroupRecord {
                        id: group_id,
                        member_count: effective_count,
                    }),
                    basic_group_full: Some((
                        group_id,
                        BasicGroupFullRecord {
                            description,
                            members,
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

    #[cfg(feature = "timed-ttl")]
    fn mute_chat_for(
        &self,
        chat_id: i64,
        duration_secs: i32,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let peer = tl::enums::InputNotifyPeer::Peer(tl::types::InputNotifyPeer {
                peer: self.resolve_input_peer(chat_id),
            });
            let (silent, mute_until) = if duration_secs <= 0 {
                (Some(false), 0)
            } else if duration_secs == tgrs_core::model::MUTE_FOREVER {
                (Some(true), i32::MAX)
            } else {
                // Timed mute: clear any permanent `silent` flag so mute expires at `mute_until`.
                (
                    Some(false),
                    (unix_now() as i32).saturating_add(duration_secs),
                )
            };
            client
                .invoke(&tl::functions::account::UpdateNotifySettings {
                    peer,
                    settings: tl::enums::InputPeerNotifySettings::Settings(
                        tl::types::InputPeerNotifySettings {
                            show_previews: None,
                            silent,
                            mute_until: Some(mute_until),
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

    #[cfg(feature = "timed-ttl")]
    fn set_chat_auto_delete_time(
        &self,
        chat_id: i64,
        ttl_secs: i32,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            client
                .invoke(&tl::functions::messages::SetHistoryTtl {
                    peer: self.resolve_input_peer(chat_id),
                    period: ttl_secs.max(0),
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    #[cfg(feature = "timed-ttl")]
    fn get_default_auto_delete_time(&self) -> BoxFuture<'_, Result<i32, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let tl::enums::DefaultHistoryTtl::Ttl(ttl) = client
                .invoke(&tl::functions::messages::GetDefaultHistoryTtl {})
                .await
                .map_err(map_invocation_error)?;
            Ok(ttl.period)
        })
    }

    #[cfg(feature = "timed-ttl")]
    fn set_default_auto_delete_time(
        &self,
        ttl_secs: i32,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            client
                .invoke(&tl::functions::messages::SetDefaultHistoryTtl {
                    period: ttl_secs.max(0),
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    #[cfg(feature = "timed-ttl")]
    fn get_account_ttl_days(&self) -> BoxFuture<'_, Result<i32, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let tl::enums::AccountDaysTtl::Ttl(ttl) = client
                .invoke(&tl::functions::account::GetAccountTtl {})
                .await
                .map_err(map_invocation_error)?;
            Ok(ttl.days)
        })
    }

    #[cfg(feature = "timed-ttl")]
    fn set_account_ttl_days(&self, days: i32) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            client
                .invoke(&tl::functions::account::SetAccountTtl {
                    ttl: tl::enums::AccountDaysTtl::Ttl(tl::types::AccountDaysTtl {
                        days: days.max(30),
                    }),
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    #[cfg(feature = "timed-ttl")]
    fn get_message_read_participants(
        &self,
        chat_id: i64,
        message_id: i64,
    ) -> BoxFuture<'_, Result<Vec<tgrs_core::model::ReadParticipant>, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let list = client
                .invoke(&tl::functions::messages::GetMessageReadParticipants {
                    peer: self.resolve_input_peer(chat_id),
                    msg_id: message_id as i32,
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(list
                .into_iter()
                .map(
                    |tl::enums::ReadParticipantDate::Date(r)| tgrs_core::model::ReadParticipant {
                        user_id: r.user_id,
                        read_date: r.date,
                    },
                )
                .collect())
        })
    }

    #[cfg(feature = "contacts")]
    fn get_contacts(
        &self,
    ) -> BoxFuture<'_, Result<Vec<tgrs_core::model::ContactRecord>, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let res = client
                .invoke(&tl::functions::contacts::GetContacts { hash: 0 })
                .await
                .map_err(map_invocation_error)?;
            let tl::enums::contacts::Contacts::Contacts(c) = res else {
                return Ok(Vec::new());
            };
            let mut out = Vec::new();
            for u in c.users {
                let tl::enums::User::User(user) = u else {
                    continue;
                };
                if let Some(hash) = user.access_hash {
                    self.peers.lock().unwrap().user_hashes.insert(user.id, hash);
                }
                let is_online = matches!(user.status, Some(tl::enums::UserStatus::Online(_)));
                out.push(tgrs_core::model::ContactRecord {
                    user_id: user.id,
                    first_name: user.first_name.unwrap_or_default(),
                    last_name: user.last_name.unwrap_or_default(),
                    phone_number: user.phone.unwrap_or_default(),
                    username: user.username.unwrap_or_default(),
                    is_online,
                });
            }
            Ok(out)
        })
    }

    #[cfg(feature = "contacts")]
    fn add_contact(
        &self,
        user_id: Option<i64>,
        phone: String,
        first_name: String,
        last_name: String,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            if let Some(uid) = user_id.filter(|&id| id != 0) {
                client
                    .invoke(&tl::functions::contacts::AddContact {
                        add_phone_privacy_exception: false,
                        id: self.resolve_input_user(uid),
                        first_name,
                        last_name,
                        phone,
                        note: None,
                    })
                    .await
                    .map_err(map_invocation_error)?;
            } else {
                client
                    .invoke(&tl::functions::contacts::ImportContacts {
                        contacts: vec![tl::enums::InputContact::InputPhoneContact(
                            tl::types::InputPhoneContact {
                                client_id: random_i64(),
                                phone,
                                first_name,
                                last_name,
                                note: None,
                            },
                        )],
                    })
                    .await
                    .map_err(map_invocation_error)?;
            }
            Ok(())
        })
    }

    #[cfg(feature = "contacts")]
    fn delete_contact(&self, user_id: i64) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            client
                .invoke(&tl::functions::contacts::DeleteContacts {
                    id: vec![self.resolve_input_user(user_id)],
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    #[cfg(feature = "contacts")]
    fn share_contact(
        &self,
        to: Destination,
        contact: tgrs_core::model::MessageContact,
    ) -> BoxFuture<'_, Result<MessageEntry, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let updates = client
                .invoke(&tl::functions::messages::SendMedia {
                    silent: to.silent,
                    background: false,
                    clear_draft: false,
                    noforwards: false,
                    update_stickersets_order: false,
                    invert_media: false,
                    allow_paid_floodskip: false,
                    peer: self.resolve_input_peer(to.chat_id),
                    reply_to: build_input_reply_to(&to),
                    media: tl::enums::InputMedia::Contact(tl::types::InputMediaContact {
                        phone_number: contact.phone_number.clone(),
                        first_name: contact.first_name.clone(),
                        last_name: contact.last_name.clone(),
                        vcard: String::new(),
                    }),
                    message: String::new(),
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
            let id = extract_sent_message_id(&updates).unwrap_or_else(next_fallback_message_id);
            let label = if contact.phone_number.is_empty() {
                format!("👤 {}", contact.full_name())
            } else {
                format!("👤 {} · {}", contact.full_name(), contact.phone_number)
            };
            Ok(MessageEntry::from_parts(
                id,
                TdMessageSender::User(self.my_user_id()),
                vec![vec![TextSpan::plain(label)]],
                MessageContentType::Other,
                None,
                None,
                unix_now() as i32,
                false,
                false,
                Vec::new(),
                true,
            )
            .with_contact(Some(contact)))
        })
    }

    #[cfg(feature = "scheduled-messages")]
    fn send_scheduled_message(
        &self,
        to: Destination,
        text: String,
        spec: tgrs_core::model::ScheduleSpec,
    ) -> BoxFuture<'_, Result<MessageEntry, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let reply_to = build_input_reply_to(&to);
            let (plain, entities) = parse_outgoing_markdown(&text);
            let req = tl::functions::messages::SendMessage {
                no_webpage: to.link_preview.is_disabled,
                silent: to.silent,
                background: false,
                clear_draft: true,
                noforwards: false,
                update_stickersets_order: false,
                invert_media: to.link_preview.show_above_text,
                allow_paid_floodskip: false,
                peer: self.resolve_input_peer(to.chat_id),
                reply_to,
                message: plain.clone(),
                random_id: random_i64(),
                reply_markup: None,
                entities: entities.clone(),
                schedule_date: Some(spec.tl_schedule_date()),
                schedule_repeat_period: None,
                send_as: None,
                quick_reply_shortcut: None,
                effect: None,
                allow_paid_stars: None,
                suggested_post: None,
                rich_message: None,
            };
            let updates = client.invoke(&req).await.map_err(map_invocation_error)?;
            let id = extract_sent_message_id(&updates).unwrap_or_else(next_fallback_message_id);
            let lines = format_tl_entities(&plain, entities.as_deref());
            Ok(MessageEntry::from_parts(
                id,
                TdMessageSender::User(self.my_user_id()),
                if lines.is_empty() {
                    vec![vec![TextSpan::plain("")]]
                } else {
                    lines
                },
                MessageContentType::Text,
                None,
                None,
                spec.tl_schedule_date(),
                false,
                false,
                Vec::new(),
                true,
            ))
        })
    }

    #[cfg(feature = "scheduled-messages")]
    fn get_scheduled_messages(
        &self,
        chat_id: i64,
    ) -> BoxFuture<'_, Result<Vec<tgrs_core::model::ScheduledMessageEntry>, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let res = client
                .invoke(&tl::functions::messages::GetScheduledHistory {
                    peer: self.resolve_input_peer(chat_id),
                    hash: 0,
                })
                .await
                .map_err(map_invocation_error)?;
            let messages = match res {
                tl::enums::messages::Messages::Messages(m) => m.messages,
                tl::enums::messages::Messages::Slice(m) => m.messages,
                tl::enums::messages::Messages::ChannelMessages(m) => m.messages,
                tl::enums::messages::Messages::NotModified(_) => Vec::new(),
            };
            Ok(messages
                .iter()
                .filter_map(|m| message_from_tl(m, Some(chat_id), Some(self)))
                .map(|(_, entry)| {
                    let schedule_date = entry.timestamp();
                    tgrs_core::model::ScheduledMessageEntry {
                        message: entry,
                        schedule_date,
                    }
                })
                .collect())
        })
    }

    #[cfg(feature = "scheduled-messages")]
    fn send_scheduled_now(
        &self,
        chat_id: i64,
        message_ids: Vec<i64>,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            client
                .invoke(&tl::functions::messages::SendScheduledMessages {
                    peer: self.resolve_input_peer(chat_id),
                    id: message_ids.into_iter().map(|id| id as i32).collect(),
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    #[cfg(feature = "scheduled-messages")]
    fn delete_scheduled_messages(
        &self,
        chat_id: i64,
        message_ids: Vec<i64>,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            client
                .invoke(&tl::functions::messages::DeleteScheduledMessages {
                    peer: self.resolve_input_peer(chat_id),
                    id: message_ids.into_iter().map(|id| id as i32).collect(),
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    #[cfg(feature = "bot-keyboards")]
    fn get_bot_callback_answer(
        &self,
        chat_id: i64,
        message_id: i64,
        data: Vec<u8>,
    ) -> BoxFuture<'_, Result<tgrs_core::model::CallbackAnswer, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let tl::enums::messages::BotCallbackAnswer::Answer(ans) = client
                .invoke(&tl::functions::messages::GetBotCallbackAnswer {
                    game: false,
                    peer: self.resolve_input_peer(chat_id),
                    msg_id: message_id as i32,
                    data: Some(data),
                    password: None,
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(tgrs_core::model::CallbackAnswer {
                message: ans.message,
                alert: ans.alert,
                url: ans.url,
            })
        })
    }

    #[cfg(feature = "extended-profile")]
    fn get_web_authorizations(
        &self,
    ) -> BoxFuture<'_, Result<Vec<tgrs_core::model::WebAuthorization>, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let tl::enums::account::WebAuthorizations::Authorizations(res) = client
                .invoke(&tl::functions::account::GetWebAuthorizations {})
                .await
                .map_err(map_invocation_error)?;
            Ok(res
                .authorizations
                .into_iter()
                .map(|tl::enums::WebAuthorization::Authorization(a)| {
                    tgrs_core::model::WebAuthorization {
                        hash: a.hash,
                        domain: a.domain,
                        browser: a.browser,
                        platform: a.platform,
                        region: a.region,
                        date_active: a.date_active,
                    }
                })
                .collect())
        })
    }

    #[cfg(feature = "extended-profile")]
    fn reset_web_authorization(&self, hash: i64) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            client
                .invoke(&tl::functions::account::ResetWebAuthorization { hash })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    #[cfg(feature = "extended-profile")]
    fn reset_all_web_authorizations(&self) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            client
                .invoke(&tl::functions::account::ResetWebAuthorizations {})
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    #[cfg(feature = "extended-profile")]
    fn update_birthday(
        &self,
        birthday: Option<tgrs_core::model::Birthdate>,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            client
                .invoke(&tl::functions::account::UpdateBirthday {
                    birthday: birthday.map(|b| {
                        tl::enums::Birthday::Birthday(tl::types::Birthday {
                            day: b.day,
                            month: b.month,
                            year: b.year,
                        })
                    }),
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    #[cfg(feature = "extended-profile")]
    fn update_personal_channel(
        &self,
        channel_id: Option<i64>,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let channel = match channel_id {
                None => tl::enums::InputChannel::Empty,
                Some(cid) => self.resolve_input_channel(cid).ok_or_else(|| {
                    ClientError::new(400, format!("channel {cid} is not in peer cache"))
                })?,
            };
            client
                .invoke(&tl::functions::account::UpdatePersonalChannel { channel })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    #[cfg(feature = "extended-profile")]
    fn update_profile_color(
        &self,
        color_id: Option<i32>,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            client
                .invoke(&tl::functions::account::UpdateColor {
                    for_profile: true,
                    color: color_id.map(|id| {
                        tl::enums::PeerColor::Color(tl::types::PeerColor {
                            color: Some(id),
                            background_emoji_id: None,
                        })
                    }),
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    #[cfg(feature = "tdesktop-theme")]
    fn get_cloud_themes(
        &self,
    ) -> BoxFuture<'_, Result<Vec<tgrs_core::model::CloudTheme>, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let res = client
                .invoke(&tl::functions::account::GetThemes {
                    format: "tdesktop".to_owned(),
                    hash: 0,
                })
                .await
                .map_err(map_invocation_error)?;
            let tl::enums::account::Themes::Themes(list) = res else {
                return Ok(Vec::new());
            };
            Ok(list
                .themes
                .into_iter()
                .map(|tl::enums::Theme::Theme(t)| {
                    let (accent_color, is_dark) = t
                        .settings
                        .as_ref()
                        .and_then(|v| v.first())
                        .map(|tl::enums::ThemeSettings::Settings(s)| {
                            let dark = matches!(
                                s.base_theme,
                                tl::enums::BaseTheme::Night | tl::enums::BaseTheme::Tinted
                            );
                            ((s.accent_color as u32) & 0x00ff_ffff, dark)
                        })
                        .unwrap_or((0x0052_88c1, true));
                    tgrs_core::model::CloudTheme {
                        id: t.id,
                        access_hash: t.access_hash,
                        slug: t.slug,
                        title: t.title,
                        accent_color,
                        is_default: t.default,
                        is_dark,
                    }
                })
                .collect())
        })
    }

    #[cfg(feature = "tdesktop-theme")]
    fn install_cloud_theme(
        &self,
        id: i64,
        access_hash: i64,
        is_dark: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            client
                .invoke(&tl::functions::account::InstallTheme {
                    dark: is_dark,
                    theme: Some(tl::enums::InputTheme::Theme(tl::types::InputTheme {
                        id,
                        access_hash,
                    })),
                    format: Some("tdesktop".to_owned()),
                    base_theme: Some(if is_dark {
                        tl::enums::BaseTheme::Night
                    } else {
                        tl::enums::BaseTheme::Day
                    }),
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(())
        })
    }

    #[cfg(feature = "tdesktop-theme")]
    fn create_cloud_theme(
        &self,
        draft: tgrs_core::model::CloudThemeDraft,
    ) -> BoxFuture<'_, Result<tgrs_core::model::CloudTheme, ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            let slug = format!("tgrs{:x}", random_i64().unsigned_abs() & 0xffff_ffff);
            let settings = tl::enums::InputThemeSettings::Settings(tl::types::InputThemeSettings {
                message_colors_animated: false,
                base_theme: if draft.is_dark {
                    tl::enums::BaseTheme::Night
                } else {
                    tl::enums::BaseTheme::Day
                },
                accent_color: (draft.accent_color & 0x00ff_ffff) as i32,
                outbox_accent_color: Some((draft.out_color & 0x00ff_ffff) as i32),
                message_colors: None,
                wallpaper: None,
                wallpaper_settings: None,
            });
            let tl::enums::Theme::Theme(t) = client
                .invoke(&tl::functions::account::CreateTheme {
                    slug,
                    title: draft.title,
                    document: None,
                    settings: Some(vec![settings]),
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(tgrs_core::model::CloudTheme {
                id: t.id,
                access_hash: t.access_hash,
                slug: t.slug,
                title: t.title,
                accent_color: draft.accent_color,
                is_default: t.default,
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
            let client = self.ensure_client().await?;
            let settings = tl::enums::InputThemeSettings::Settings(tl::types::InputThemeSettings {
                message_colors_animated: false,
                base_theme: if draft.is_dark {
                    tl::enums::BaseTheme::Night
                } else {
                    tl::enums::BaseTheme::Day
                },
                accent_color: (draft.accent_color & 0x00ff_ffff) as i32,
                outbox_accent_color: Some((draft.out_color & 0x00ff_ffff) as i32),
                message_colors: None,
                wallpaper: None,
                wallpaper_settings: None,
            });
            let tl::enums::Theme::Theme(t) = client
                .invoke(&tl::functions::account::UpdateTheme {
                    format: "tdesktop".to_owned(),
                    theme: tl::enums::InputTheme::Theme(tl::types::InputTheme { id, access_hash }),
                    slug: None,
                    title: Some(draft.title),
                    document: None,
                    settings: Some(vec![settings]),
                })
                .await
                .map_err(map_invocation_error)?;
            Ok(tgrs_core::model::CloudTheme {
                id: t.id,
                access_hash: t.access_hash,
                slug: t.slug,
                title: t.title,
                accent_color: draft.accent_color,
                is_default: t.default,
                is_dark: draft.is_dark,
            })
        })
    }

    #[cfg(feature = "tdesktop-theme")]
    fn save_cloud_theme(
        &self,
        id: i64,
        access_hash: i64,
        unsave: bool,
    ) -> BoxFuture<'_, Result<(), ClientError>> {
        Box::pin(async move {
            let client = self.ensure_client().await?;
            client
                .invoke(&tl::functions::account::SaveTheme {
                    theme: tl::enums::InputTheme::Theme(tl::types::InputTheme { id, access_hash }),
                    unsave,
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
            let pool = self.ensure_pool().await?;
            let conn = file_download_connection(file_id);
            // Telegram requires `limit` to be a power-of-two multiple of 4096, <= 512 KiB.
            let chunk_limit = (limit as i32).clamp(4096, 512 * 1024);
            let req = tl::functions::upload::GetFile {
                precise: true,
                cdn_supported: cfg!(feature = "cdn"),
                location: reg.location.clone(),
                offset,
                limit: chunk_limit,
            };
            let (resp, active_dc) = match pool.handle.invoke_for_files(reg.dc_id, conn, &req).await
            {
                Ok(r) => (r, reg.dc_id),
                Err(InvocationError::Rpc(ref rpc)) if rpc.code == 303 && rpc.value.is_some() => {
                    let new_dc = rpc.value.unwrap() as i32;
                    if let Some(entry) = self.peers.lock().unwrap().files.get_mut(&file_id) {
                        entry.dc_id = new_dc;
                    }
                    let r = pool
                        .handle
                        .invoke_for_files(new_dc, conn, &req)
                        .await
                        .map_err(map_invocation_error)?;
                    (r, new_dc)
                }
                Err(err) => return Err(map_invocation_error(err)),
            };
            #[cfg(not(feature = "cdn"))]
            let _ = active_dc;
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
                #[cfg(feature = "cdn")]
                tl::enums::upload::File::CdnRedirect(redirect) => {
                    let bytes = match download_cdn_chunk(
                        &pool,
                        active_dc,
                        conn,
                        &redirect,
                        offset,
                        chunk_limit,
                    )
                    .await?
                    {
                        Some(bytes) => bytes,
                        None => {
                            let fallback_req = tl::functions::upload::GetFile {
                                cdn_supported: false,
                                ..req
                            };
                            match pool
                                .handle
                                .invoke_for_files(active_dc, conn, &fallback_req)
                                .await
                                .map_err(map_invocation_error)?
                            {
                                tl::enums::upload::File::File(f) => f.bytes,
                                tl::enums::upload::File::CdnRedirect(_) => {
                                    return Err(ClientError::new(
                                        502,
                                        "CDN_REDIRECT_AFTER_FALLBACK",
                                    ));
                                }
                            }
                        }
                    };
                    let eof = bytes.len() < chunk_limit as usize
                        || (reg.total_size > 0 && offset + bytes.len() as i64 >= reg.total_size);
                    Ok(FileChunk {
                        bytes,
                        total_size: reg.total_size,
                        eof,
                    })
                }
                #[cfg(not(feature = "cdn"))]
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

fn compute_next_dialog_cursor(
    is_slice: bool,
    chats: &[ChatRecord],
    resolve_peer: impl Fn(i64) -> tl::enums::InputPeer,
) -> DialogCursor {
    if !is_slice || chats.is_empty() {
        return DialogCursor {
            exhausted: true,
            ..DialogCursor::default()
        };
    }
    let anchor = chats
        .iter()
        .rev()
        .find(|c| !c.positions.iter().any(|p| p.is_pinned))
        .or_else(|| chats.last());
    let Some(chat) = anchor else {
        return DialogCursor {
            exhausted: true,
            ..DialogCursor::default()
        };
    };
    let (offset_date, offset_id) = chat
        .last_message
        .as_ref()
        .map_or((0, 0), |m| (m.timestamp(), m.id() as i32));
    DialogCursor {
        offset_date,
        offset_id,
        offset_peer: resolve_peer(chat.id),
        exhausted: false,
    }
}

fn supergroup_record_from_tl(ch: &tl::types::Channel, member_count: i32) -> SupergroupRecord {
    let mut active_usernames = Vec::new();
    if let Some(u) = ch.username.as_ref().filter(|u| !u.is_empty()) {
        active_usernames.push(u.clone());
    }
    if let Some(list) = &ch.usernames {
        for tl::enums::Username::Username(item) in list {
            if item.active
                && !item.username.is_empty()
                && !active_usernames.contains(&item.username)
            {
                active_usernames.push(item.username.clone());
            }
        }
    }
    SupergroupRecord {
        id: ch.id,
        active_usernames,
        member_count,
        is_forum: ch.forum,
        is_channel: ch.broadcast,
    }
}

fn basic_group_members_from_tl(
    participants: &tl::enums::ChatParticipants,
) -> Vec<BasicGroupMemberRecord> {
    let tl::enums::ChatParticipants::Participants(p) = participants else {
        return Vec::new();
    };
    p.participants
        .iter()
        .map(|entry| match entry {
            tl::enums::ChatParticipant::Creator(c) => BasicGroupMemberRecord {
                user_id: c.user_id,
                role: Some(t!("store-owner").to_owned()),
            },
            tl::enums::ChatParticipant::Admin(a) => BasicGroupMemberRecord {
                user_id: a.user_id,
                role: Some(t!("store-admin").to_owned()),
            },
            tl::enums::ChatParticipant::Participant(m) => BasicGroupMemberRecord {
                user_id: m.user_id,
                role: None,
            },
        })
        .collect()
}

fn format_tl_birthday(birthday: &tl::enums::Birthday) -> String {
    let tl::enums::Birthday::Birthday(b) = birthday;
    match b.year {
        Some(year) if year > 0 => format!("{:02}.{:02}.{year:04}", b.day, b.month),
        _ => format!("{:02}.{:02}", b.day, b.month),
    }
}

fn decode_forum_topics_page(
    chat_id: i64,
    res: tl::types::messages::ForumTopics,
    transport: Option<&GrammersTransport>,
) -> (Vec<TopicEntry>, Option<(i32, i32, i32)>) {
    let mut msg_by_id: HashMap<i32, MessageEntry> = HashMap::with_capacity(res.messages.len());
    for m in &res.messages {
        if let Some((_, entry)) = message_from_tl(m, Some(chat_id), transport) {
            msg_by_id.insert(entry.id() as i32, entry);
        }
    }

    let mut out = Vec::with_capacity(res.topics.len());
    let mut last_cursor: Option<(i32, i32, i32)> = None;
    for topic in res.topics {
        if let tl::enums::ForumTopic::Topic(t) = topic {
            let last_message = msg_by_id.get(&t.top_message).cloned();
            let draft = match t.draft {
                Some(tl::enums::DraftMessage::Message(d)) => d.message,
                _ => String::new(),
            };
            let order_date = last_message
                .as_ref()
                .map_or(t.date, MessageEntry::timestamp);
            last_cursor = Some((order_date, t.top_message, t.id));
            out.push(TopicEntry {
                chat_id,
                topic_id: t.id,
                name: t.title,
                is_general: t.id == 1,
                is_pinned: t.pinned,
                is_closed: t.closed,
                is_hidden: t.hidden,
                is_muted: match t.notify_settings {
                    tl::enums::PeerNotifySettings::Settings(s) => is_muted(&s),
                },
                order: i64::from(order_date),
                unread_count: t.unread_count,
                unread_mention_count: t.unread_mentions_count,
                last_read_inbox_message_id: i64::from(t.read_inbox_max_id),
                last_read_outbox_message_id: i64::from(t.read_outbox_max_id),
                last_message,
                draft,
            });
        }
    }
    (out, last_cursor)
}

fn chat_settings_from_tl(
    chat_id: i64,
    title: String,
    scope: NotificationScope,
    settings: &tl::types::PeerNotifySettings,
    mentions: Option<bool>,
    pinned_messages: Option<bool>,
) -> ChatSettings {
    let alerts = if settings.silent.is_some() || settings.mute_until.is_some() {
        Some(!is_muted(settings))
    } else {
        None
    };
    ChatSettings {
        chat_id,
        title,
        scope,
        alerts,
        preview: settings.show_previews,
        mentions,
        pinned_messages,
    }
}

fn build_updated_notify_settings(
    existing: Option<&tl::types::PeerNotifySettings>,
    option: NotificationOption,
    value: Option<bool>,
) -> tl::types::InputPeerNotifySettings {
    let mut settings = tl::types::InputPeerNotifySettings {
        show_previews: existing.and_then(|s| s.show_previews),
        silent: existing.and_then(|s| s.silent),
        mute_until: existing.and_then(|s| s.mute_until),
        sound: None,
        stories_muted: existing.and_then(|s| s.stories_muted),
        stories_hide_sender: existing.and_then(|s| s.stories_hide_sender),
        stories_sound: None,
    };
    match option {
        NotificationOption::Alerts => match value {
            Some(enabled) => {
                settings.silent = Some(!enabled);
                settings.mute_until = Some(if enabled { 0 } else { i32::MAX });
            }
            None => {
                settings.silent = None;
                settings.mute_until = None;
            }
        },
        NotificationOption::Preview => {
            settings.show_previews = value;
        }
        NotificationOption::Mentions | NotificationOption::PinnedMessages => {}
    }
    settings
}

fn blocked_peer_names(users: &[UserRecord], chats: &[tl::enums::Chat]) -> HashMap<i64, String> {
    let mut names: HashMap<i64, String> = users.iter().map(|u| (u.id, u.full_name())).collect();
    for chat in chats {
        match chat {
            tl::enums::Chat::Chat(g) if !g.title.is_empty() => {
                names.insert(-g.id, g.title.clone());
            }
            tl::enums::Chat::Channel(ch) if !ch.title.is_empty() => {
                names.insert(channel_to_bot_api_id(ch.id), ch.title.clone());
            }
            _ => {}
        }
    }
    names
}

fn classify_session_device_kind(platform: &str, device_model: &str, app_name: &str) -> DeviceKind {
    let combined = format!("{platform} {device_model} {app_name}").to_ascii_lowercase();
    if combined.contains("android")
        || combined.contains("ios")
        || combined.contains("iphone")
        || combined.contains("ipad")
    {
        DeviceKind::Phone
    } else if combined.contains("web")
        || combined.contains("chrome")
        || combined.contains("firefox")
        || combined.contains("safari")
        || combined.contains("edge")
        || combined.contains("opera")
        || combined.contains("brave")
        || combined.contains("vivaldi")
    {
        DeviceKind::Browser
    } else {
        DeviceKind::Computer
    }
}

fn session_entry_from_tl(a: tl::types::Authorization) -> SessionEntry {
    let system = join_non_empty(&[&a.platform, &a.system_version], " ");
    let device_kind = classify_session_device_kind(&a.platform, &a.device_model, &a.app_name);
    SessionEntry {
        id: a.hash,
        is_current: a.current,
        is_unconfirmed: a.unconfirmed,
        is_password_pending: a.password_pending,
        application: join_non_empty(&[&a.app_name, &a.app_version], " "),
        device: join_non_empty(&[&a.device_model, &system], " · "),
        location: join_non_empty(&[&a.region, &a.country], ", "),
        ip_address: a.ip.trim().to_owned(),
        last_active: if a.current {
            t!("status-online").to_owned()
        } else {
            tgrs_core::model::format_timestamp_at(
                a.date_active,
                jiff::ZonedDateTime::now().date(),
                &jiff::tz::TimeZone::system(),
            )
        },
        device_kind,
    }
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

#[cfg(feature = "cdn")]
fn parse_cdn_config_keys(cfg: tl::types::CdnConfig) -> HashMap<i32, Vec<RsaKey>> {
    let mut keys = HashMap::<i32, Vec<RsaKey>>::new();
    for tl::enums::CdnPublicKey::Key(key) in cfg.public_keys {
        match RsaKey::from_pem(&key.public_key) {
            Some(rsa_key) => keys.entry(key.dc_id).or_default().push(rsa_key),
            None => tracing::warn!(dc_id = key.dc_id, "ignoring invalid CDN RSA PEM key"),
        }
    }
    keys
}

#[cfg(feature = "cdn")]
async fn load_cdn_keys(
    pool: &PoolRef,
    dc_id: i32,
    force_reload: bool,
) -> Result<(), InvocationError> {
    let mut loaded = pool.cdn_dcs_with_keys.lock().await;
    if !force_reload && loaded.contains(&dc_id) {
        return Ok(());
    }
    let keys = parse_cdn_config_keys(pool.client.fetch_cdn_config().await?);
    *loaded = keys.keys().copied().collect();
    for (dc, rsa_keys) in keys {
        pool.handle.set_cdn_keys(dc, rsa_keys);
    }
    if loaded.contains(&dc_id) {
        Ok(())
    } else {
        Err(InvocationError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("no CDN RSA keys published for dc {dc_id}"),
        )))
    }
}

#[cfg(feature = "cdn")]
async fn invoke_in_cdn<R: tl::RemoteCall>(
    pool: &PoolRef,
    dc_id: i32,
    conn: FileConnection,
    req: &R,
) -> Result<R::Return, InvocationError> {
    load_cdn_keys(pool, dc_id, false).await?;
    match pool.handle.invoke_in_cdn(dc_id, conn, req).await {
        Err(InvocationError::Authentication(AuthenticationError::UnknownFingerprints {
            ..
        })) => load_cdn_keys(pool, dc_id, true).await?,
        Err(InvocationError::Transport(_)) => {}
        result => return result,
    }
    pool.handle.invoke_in_cdn(dc_id, conn, req).await
}

#[cfg(feature = "cdn")]
async fn download_cdn_chunk(
    pool: &PoolRef,
    main_dc: i32,
    conn: FileConnection,
    redirect: &tl::types::upload::FileCdnRedirect,
    offset: i64,
    limit: i32,
) -> Result<Option<Vec<u8>>, ClientError> {
    let mut hashes = redirect.file_hashes.clone();
    let mut reuploaded = false;
    let encrypted = loop {
        let cdn_req = tl::functions::upload::GetCdnFile {
            file_token: redirect.file_token.clone(),
            offset,
            limit,
        };
        let cdn_resp = match invoke_in_cdn(pool, redirect.dc_id, conn, &cdn_req).await {
            Ok(resp) => resp,
            Err(err) if err.is("FILE_TOKEN_INVALID") || err.is("REQUEST_TOKEN_INVALID") => {
                return Ok(None);
            }
            Err(err) => return Err(map_invocation_error(err)),
        };
        match cdn_resp {
            tl::enums::upload::CdnFile::File(file) => break file.bytes,
            tl::enums::upload::CdnFile::ReuploadNeeded(reupload) => {
                if reuploaded {
                    return Ok(None);
                }
                reuploaded = true;
                hashes = pool
                    .client
                    .invoke_in_dc(
                        main_dc,
                        &tl::functions::upload::ReuploadCdnFile {
                            file_token: redirect.file_token.clone(),
                            request_token: reupload.request_token,
                        },
                    )
                    .await
                    .map_err(map_invocation_error)?;
            }
        }
    };

    let to_cdn_hashes =
        |raw: &[tl::enums::FileHash]| -> Result<Vec<grammers_crypto::cdn::CdnFileHash>, ClientError> {
            raw.iter()
                .map(|tl::enums::FileHash::Hash(h)| {
                    let hash: [u8; grammers_crypto::cdn::CDN_HASH_LEN] = h
                        .hash
                        .as_slice()
                        .try_into()
                        .map_err(|_| ClientError::new(502, "CDN_HASH_LEN_INVALID"))?;
                    Ok(grammers_crypto::cdn::CdnFileHash {
                        offset: h.offset,
                        limit: h.limit,
                        hash,
                    })
                })
                .collect()
        };

    let mut parsed_hashes = to_cdn_hashes(&hashes)?;
    let end = offset.saturating_add(encrypted.len() as i64);
    let covered = parsed_hashes
        .iter()
        .any(|h| h.offset <= offset && h.offset.saturating_add(i64::from(h.limit)) >= end);
    if !covered {
        hashes = pool
            .client
            .invoke_in_dc(
                main_dc,
                &tl::functions::upload::GetCdnFileHashes {
                    file_token: redirect.file_token.clone(),
                    offset,
                },
            )
            .await
            .map_err(map_invocation_error)?;
        parsed_hashes = to_cdn_hashes(&hashes)?;
    }

    let mut buf = encrypted;
    grammers_crypto::cdn::decrypt_and_verify_cdn_chunk(
        &redirect.encryption_key,
        &redirect.encryption_iv,
        offset,
        &mut buf,
        &parsed_hashes,
    )
    .map_err(|e| ClientError::new(502, format!("CDN_VERIFY_FAILED: {e}")))?;
    Ok(Some(buf))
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
    let (quote_text, quote_offset) = match &to.reply_quote {
        Some(q) if !q.text.trim().is_empty() => (Some(q.text.clone()), Some(q.position)),
        _ => (None, None),
    };
    Some(tl::enums::InputReplyTo::Message(
        tl::types::InputReplyToMessage {
            reply_to_msg_id: reply_to_msg_id.or(top_msg_id).unwrap_or(0),
            top_msg_id,
            reply_to_peer_id: None,
            quote_text,
            quote_entities: None,
            quote_offset,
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

fn is_muted(settings: &tl::types::PeerNotifySettings) -> bool {
    settings.silent.unwrap_or(false) || i64::from(settings.mute_until.unwrap_or(0)) > unix_now()
}

fn user_status_from_tl(status: Option<&tl::enums::UserStatus>) -> UserStatusKind {
    match status {
        Some(tl::enums::UserStatus::Online(o)) => UserStatusKind::Online { expires: o.expires },
        Some(tl::enums::UserStatus::Offline(o)) => UserStatusKind::Offline {
            was_online: o.was_online,
        },
        Some(tl::enums::UserStatus::Recently(_)) => UserStatusKind::Recently,
        Some(tl::enums::UserStatus::LastWeek(_)) => UserStatusKind::LastWeek,
        Some(tl::enums::UserStatus::LastMonth(_)) => UserStatusKind::LastMonth,
        _ => UserStatusKind::Empty,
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
    let status = user_status_from_tl(u.status.as_ref());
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
        photo: None,
    }
}

fn expand_stripped_thumb(bytes: &[u8]) -> Option<String> {
    if bytes.len() < 3 || bytes[0] != 0x01 {
        return None;
    }
    const HEADER: [u8; 623] = [
        0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10, 0x4a, 0x46, 0x49, 0x46, 0x00, 0x01, 0x01, 0x00, 0x00,
        0x01, 0x00, 0x01, 0x00, 0x00, 0xff, 0xdb, 0x00, 0x43, 0x00, 0x28, 0x1c, 0x1e, 0x23, 0x1e,
        0x19, 0x28, 0x23, 0x21, 0x23, 0x2d, 0x2b, 0x28, 0x30, 0x3c, 0x64, 0x41, 0x3c, 0x37, 0x37,
        0x3c, 0x7b, 0x58, 0x5d, 0x49, 0x64, 0x91, 0x80, 0x99, 0x96, 0x8f, 0x80, 0x8c, 0x8a, 0xa0,
        0xb4, 0xe6, 0xc3, 0xa0, 0xaa, 0xda, 0xad, 0x8a, 0x8c, 0xc8, 0xff, 0xcb, 0xda, 0xee, 0xf5,
        0xff, 0xff, 0xff, 0x9b, 0xc1, 0xff, 0xff, 0xff, 0xfa, 0xff, 0xe6, 0xfd, 0xff, 0xf8, 0xff,
        0xdb, 0x00, 0x43, 0x01, 0x2b, 0x2d, 0x2d, 0x3c, 0x35, 0x3c, 0x76, 0x41, 0x41, 0x76, 0xf8,
        0xa5, 0x8c, 0xa5, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8,
        0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8,
        0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8,
        0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xf8, 0xff, 0xc0, 0x00, 0x11, 0x08, 0x00, 0x00,
        0x00, 0x00, 0x03, 0x01, 0x22, 0x00, 0x02, 0x11, 0x01, 0x03, 0x11, 0x01, 0xff, 0xc4, 0x00,
        0x1f, 0x00, 0x00, 0x01, 0x05, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b,
        0xff, 0xc4, 0x00, 0xb5, 0x10, 0x00, 0x02, 0x01, 0x03, 0x03, 0x02, 0x04, 0x03, 0x05, 0x05,
        0x04, 0x04, 0x00, 0x00, 0x01, 0x7d, 0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21,
        0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07, 0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xa1, 0x08,
        0x23, 0x42, 0xb1, 0xc1, 0x15, 0x52, 0xd1, 0xf0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0a,
        0x16, 0x17, 0x18, 0x19, 0x1a, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x34, 0x35, 0x36, 0x37,
        0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56,
        0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75,
        0x76, 0x77, 0x78, 0x79, 0x7a, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x92, 0x93,
        0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9,
        0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6,
        0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe1, 0xe2,
        0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7,
        0xf8, 0xf9, 0xfa, 0xff, 0xc4, 0x00, 0x1f, 0x01, 0x00, 0x03, 0x01, 0x01, 0x01, 0x01, 0x01,
        0x01, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05,
        0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0xff, 0xc4, 0x00, 0xb5, 0x11, 0x00, 0x02, 0x01, 0x02,
        0x04, 0x04, 0x03, 0x04, 0x07, 0x05, 0x04, 0x04, 0x00, 0x01, 0x02, 0x77, 0x00, 0x01, 0x02,
        0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61, 0x71, 0x13, 0x22,
        0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xa1, 0xb1, 0xc1, 0x09, 0x23, 0x33, 0x52, 0xf0, 0x15,
        0x62, 0x72, 0xd1, 0x0a, 0x16, 0x24, 0x34, 0xe1, 0x25, 0xf1, 0x17, 0x18, 0x19, 0x1a, 0x26,
        0x27, 0x28, 0x29, 0x2a, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47,
        0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66,
        0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x82, 0x83, 0x84,
        0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a,
        0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7,
        0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4,
        0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea,
        0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa, 0xff, 0xda, 0x00, 0x0c, 0x03, 0x01,
        0x00, 0x02, 0x11, 0x03, 0x11, 0x00, 0x3f, 0x00,
    ];
    let mut jpeg = Vec::with_capacity(HEADER.len() + bytes.len() - 3 + 2);
    jpeg.extend_from_slice(&HEADER);
    jpeg[164] = bytes[1];
    jpeg[166] = bytes[2];
    jpeg.extend_from_slice(&bytes[3..]);
    jpeg.extend_from_slice(&[0xff, 0xd9]);
    Some(STANDARD.encode(&jpeg))
}

struct PhotoSizeChoice<'a> {
    thumb_type: &'a str,
    width: i32,
    height: i32,
    size: i64,
}

fn photo_area(choice: &PhotoSizeChoice<'_>) -> i64 {
    i64::from(choice.width) * i64::from(choice.height)
}

fn positive_fallback_file_id(id: i64) -> i32 {
    (((id as u32) & 0x7fff_ffff) as i32).max(1)
}

fn next_fallback_message_id() -> i64 {
    static NEXT: AtomicI64 = AtomicI64::new(-100_000);
    NEXT.fetch_sub(1, Ordering::Relaxed)
}

fn inspect_photo_sizes(
    sizes: &[tl::enums::PhotoSize],
) -> (
    Option<PhotoSizeChoice<'_>>,
    Option<PhotoSizeChoice<'_>>,
    Option<String>,
) {
    let mut largest: Option<PhotoSizeChoice<'_>> = None;
    let mut medium: Option<PhotoSizeChoice<'_>> = None;
    let mut mini: Option<String> = None;

    for s in sizes {
        match s {
            tl::enums::PhotoSize::Size(ps) => {
                let choice = PhotoSizeChoice {
                    thumb_type: ps.r#type.as_str(),
                    width: ps.w,
                    height: ps.h,
                    size: i64::from(ps.size),
                };
                if largest
                    .as_ref()
                    .is_none_or(|cur| photo_area(&choice) >= photo_area(cur))
                {
                    largest = Some(PhotoSizeChoice { ..choice });
                }
                if choice.width <= 800
                    && medium
                        .as_ref()
                        .is_none_or(|cur| photo_area(&choice) >= photo_area(cur))
                {
                    medium = Some(choice);
                }
            }
            tl::enums::PhotoSize::Progressive(ps) => {
                let bytes = ps.sizes.last().copied().unwrap_or(0);
                let choice = PhotoSizeChoice {
                    thumb_type: ps.r#type.as_str(),
                    width: ps.w,
                    height: ps.h,
                    size: i64::from(bytes),
                };
                if largest
                    .as_ref()
                    .is_none_or(|cur| photo_area(&choice) >= photo_area(cur))
                {
                    largest = Some(PhotoSizeChoice { ..choice });
                }
                if choice.width <= 800
                    && medium
                        .as_ref()
                        .is_none_or(|cur| photo_area(&choice) >= photo_area(cur))
                {
                    medium = Some(choice);
                }
            }
            tl::enums::PhotoSize::PhotoStrippedSize(ps) if mini.is_none() => {
                mini = expand_stripped_thumb(&ps.bytes);
            }
            _ => {}
        }
    }
    (largest, medium, mini)
}

fn register_photo_file(
    transport: Option<&GrammersTransport>,
    photo: &tl::types::Photo,
    choice: &PhotoSizeChoice<'_>,
    chat_id: i64,
    message_id: i32,
) -> MediaFile {
    let key = format!("photo:{}:{}", photo.id, choice.thumb_type);
    let reg = RegisteredFile {
        dc_id: photo.dc_id,
        location: tl::enums::InputFileLocation::InputPhotoFileLocation(
            tl::types::InputPhotoFileLocation {
                id: photo.id,
                access_hash: photo.access_hash,
                file_reference: photo.file_reference.clone(),
                thumb_size: choice.thumb_type.to_owned(),
            },
        ),
        total_size: choice.size,
        chat_id,
        message_id,
    };
    if let Some(t) = transport {
        t.register_file(&key, reg)
    } else {
        MediaFile {
            id: positive_fallback_file_id(photo.id),
            local_path: String::new(),
            is_downloaded: false,
            size: choice.size,
        }
    }
}

fn media_from_photo(
    photo: &tl::types::Photo,
    chat_id: i64,
    message_id: i32,
    transport: Option<&GrammersTransport>,
) -> Option<Media> {
    let (largest, medium, minithumbnail) = inspect_photo_sizes(&photo.sizes);
    let full_choice = largest?;
    let full_file = register_photo_file(transport, photo, &full_choice, chat_id, message_id);
    let thumb_file = medium
        .as_ref()
        .filter(|m| m.thumb_type != full_choice.thumb_type)
        .map(|m| register_photo_file(transport, photo, m, chat_id, message_id));
    Some(Media {
        kind: MediaKind::Photo,
        file: full_file.clone(),
        file_name: String::new(),
        mime_type: "image/jpeg".to_owned(),
        duration_secs: 0,
        width: full_choice.width,
        height: full_choice.height,
        minithumbnail,
        preview: Some(full_file),
        thumbnail: thumb_file,
    })
}

fn media_from_document(
    doc: &tl::types::Document,
    chat_id: i64,
    message_id: i32,
    transport: Option<&GrammersTransport>,
) -> Media {
    let mut kind = MediaKind::Document;
    let mut file_name = String::new();
    let mut duration_secs = 0i32;
    let mut width = 0i32;
    let mut height = 0i32;
    let mut is_animated = false;
    let mut is_sticker = false;
    let mut is_video = false;
    let mut is_round = false;
    let mut is_voice = false;
    let mut is_audio = false;

    for attr in &doc.attributes {
        match attr {
            tl::enums::DocumentAttribute::Filename(f) => file_name = f.file_name.clone(),
            tl::enums::DocumentAttribute::ImageSize(s) => {
                width = s.w;
                height = s.h;
            }
            tl::enums::DocumentAttribute::Animated => is_animated = true,
            tl::enums::DocumentAttribute::Sticker(_) => is_sticker = true,
            tl::enums::DocumentAttribute::Video(v) => {
                is_video = true;
                is_round = v.round_message;
                duration_secs = v.duration.round() as i32;
                width = v.w;
                height = v.h;
            }
            tl::enums::DocumentAttribute::Audio(a) => {
                if a.voice {
                    is_voice = true;
                } else {
                    is_audio = true;
                }
                duration_secs = a.duration;
            }
            _ => {}
        }
    }

    if is_sticker {
        kind = MediaKind::Sticker;
    } else if is_animated {
        kind = MediaKind::Animation;
    } else if is_round {
        kind = MediaKind::VideoNote;
    } else if is_video {
        kind = MediaKind::Video;
    } else if is_voice {
        kind = MediaKind::Voice;
    } else if is_audio {
        kind = MediaKind::Audio;
    }

    let doc_key = format!("doc:{}:", doc.id);
    let doc_reg = RegisteredFile {
        dc_id: doc.dc_id,
        location: tl::enums::InputFileLocation::InputDocumentFileLocation(
            tl::types::InputDocumentFileLocation {
                id: doc.id,
                access_hash: doc.access_hash,
                file_reference: doc.file_reference.clone(),
                thumb_size: String::new(),
            },
        ),
        total_size: doc.size,
        chat_id,
        message_id,
    };
    let file = if let Some(t) = transport {
        t.register_file(&doc_key, doc_reg)
    } else {
        MediaFile {
            id: positive_fallback_file_id(doc.id),
            local_path: String::new(),
            is_downloaded: false,
            size: doc.size,
        }
    };

    let (thumb_choice, _, minithumbnail) = doc
        .thumbs
        .as_deref()
        .map(inspect_photo_sizes)
        .unwrap_or((None, None, None));

    let thumbnail = thumb_choice.map(|choice| {
        let key = format!("doc:{}:{}", doc.id, choice.thumb_type);
        let reg = RegisteredFile {
            dc_id: doc.dc_id,
            location: tl::enums::InputFileLocation::InputDocumentFileLocation(
                tl::types::InputDocumentFileLocation {
                    id: doc.id,
                    access_hash: doc.access_hash,
                    file_reference: doc.file_reference.clone(),
                    thumb_size: choice.thumb_type.to_owned(),
                },
            ),
            total_size: choice.size,
            chat_id,
            message_id,
        };
        if let Some(t) = transport {
            t.register_file(&key, reg)
        } else {
            MediaFile {
                id: positive_fallback_file_id(doc.id ^ 0x5a5a),
                local_path: String::new(),
                is_downloaded: false,
                size: choice.size,
            }
        }
    });

    let is_renderable_image = matches!(
        doc.mime_type.as_str(),
        "image/jpeg" | "image/png" | "image/webp" | "image/gif"
    );
    let preview = if is_renderable_image {
        Some(file.clone())
    } else {
        thumbnail.clone()
    };

    Media {
        kind,
        file,
        file_name,
        mime_type: doc.mime_type.clone(),
        duration_secs,
        width,
        height,
        minithumbnail,
        preview,
        thumbnail,
    }
}

/// Parses Telegram-flavor Markdown for outgoing sends/edits/captions.
pub(crate) fn parse_outgoing_markdown(
    input: &str,
) -> (String, Option<Vec<tl::enums::MessageEntity>>) {
    let (plain, entities) = parse_telegram_markdown(input);
    let entities = (!entities.is_empty()).then_some(entities);
    (plain, entities)
}

struct EntityMeta {
    style: TextStyle,
    url: Option<String>,
    target: Option<EntityTarget>,
    code_language: Option<String>,
    quote_expandable: bool,
}

/// Maps a decoded Layer 238 [`EntityKind`] and its slice text to `tgrs-core` style and
/// interactive metadata, matching `tgrs-tdlib`'s entity mapping 1:1.
fn entity_kind_meta(kind: &EntityKind, slice: &str) -> Option<EntityMeta> {
    let mut meta = EntityMeta {
        style: TextStyle::PLAIN,
        url: None,
        target: None,
        code_language: None,
        quote_expandable: false,
    };
    match kind {
        EntityKind::Italic => meta.style = TextStyle::ITALIC,
        EntityKind::Bold | EntityKind::Cashtag => meta.style = TextStyle::BOLD,
        EntityKind::Hashtag => {
            meta.style = TextStyle::BOLD;
            let trimmed = slice.trim();
            if !trimmed.is_empty() {
                meta.target = Some(EntityTarget::Hashtag(trimmed.to_owned()));
            }
        }
        EntityKind::Mention => {
            meta.style = TextStyle::MENTION;
            let user = slice.trim().trim_start_matches('@');
            if !user.is_empty() {
                meta.target = Some(EntityTarget::Mention(user.to_owned()));
            }
        }
        EntityKind::MentionName { .. } | EntityKind::InputMentionName { .. } => {
            meta.style = TextStyle::MENTION;
        }
        EntityKind::Url => {
            meta.style = TextStyle::LINK;
            meta.target = Some(EntityTarget::Url(slice.to_owned()));
        }
        EntityKind::Email => {
            meta.style = TextStyle::LINK;
            meta.target = Some(EntityTarget::Email(slice.to_owned()));
        }
        EntityKind::Phone => {
            meta.style = TextStyle::LINK;
            meta.target = Some(EntityTarget::Phone(slice.to_owned()));
        }
        EntityKind::TextUrl { url } => {
            meta.style = TextStyle::LINK;
            meta.url = Some(url.clone());
            meta.target = Some(EntityTarget::Url(url.clone()));
        }
        EntityKind::Underline | EntityKind::TonAddress | EntityKind::BankCard => {
            meta.style = TextStyle::UNDERLINE;
        }
        EntityKind::Strike => meta.style = TextStyle::STRIKETHROUGH,
        EntityKind::Code => meta.style = TextStyle::CODE,
        EntityKind::Pre { language } => {
            meta.style = TextStyle::CODE;
            meta.code_language = Some(language.clone());
        }
        EntityKind::Blockquote { collapsed } => {
            meta.style = TextStyle::DIM;
            meta.quote_expandable = *collapsed;
        }
        EntityKind::Spoiler => meta.style = TextStyle::SPOILER,
        EntityKind::BotCommand => {
            meta.style = TextStyle::MENTION;
            let cmd = slice.trim();
            if !cmd.is_empty() {
                meta.target = Some(EntityTarget::BotCommand(cmd.to_owned()));
            }
        }
        EntityKind::FormattedDate { date, .. } => {
            meta.style = TextStyle::UNDERLINE;
            meta.target = Some(EntityTarget::FormattedDate(*date));
        }
        EntityKind::Unknown
        | EntityKind::CustomEmoji { .. }
        | EntityKind::DiffInsert
        | EntityKind::DiffReplace { .. }
        | EntityKind::DiffDelete => return None,
    }
    Some(meta)
}

/// Converts Telegram plain text and optional Layer 238 [`tl::enums::MessageEntity`] list into
/// styled [`TextLine`] spans with combined overlapping styles, clickable targets, code block
/// languages, and expandable blockquote metadata.
pub(crate) fn format_tl_entities(
    text: &str,
    entities: Option<&[tl::enums::MessageEntity]>,
) -> Vec<TextLine> {
    if text.is_empty() {
        return Vec::new();
    }
    let Some(raw_entities) = entities.filter(|e| !e.is_empty()) else {
        return vec![vec![TextSpan::plain(text)]];
    };

    let decoded = decode_entities(text, raw_entities);
    let mut code_blocks: Vec<(usize, usize)> = Vec::new();
    let mut active: Vec<(usize, usize, EntityMeta)> = Vec::new();
    let mut cuts: Vec<usize> = vec![0, text.len()];

    for entity in &decoded {
        let start = entity.range.start.min(text.len());
        let end = entity.range.end.min(text.len());
        if start >= end || !text.is_char_boundary(start) || !text.is_char_boundary(end) {
            continue;
        }
        if matches!(entity.kind, EntityKind::Pre { .. }) {
            code_blocks.push((start, end));
        }
        if let Some(meta) = entity_kind_meta(&entity.kind, &text[start..end]) {
            cuts.push(start);
            cuts.push(end);
            active.push((start, end, meta));
        }
    }

    if active.is_empty() {
        return vec![vec![TextSpan::plain(text)]];
    }

    cuts.sort_unstable();
    cuts.dedup();

    let mut spans: Vec<TextSpan> = Vec::new();
    for pair in cuts.windows(2) {
        let (start, end) = (pair[0], pair[1]);
        if start >= end {
            continue;
        }
        let mut style = TextStyle::PLAIN;
        let mut url: Option<String> = None;
        let mut target: Option<EntityTarget> = None;
        let mut code_language: Option<String> = None;
        let mut quote_expandable = false;

        for (es, ee, meta) in &active {
            if *es <= start && *ee >= end {
                style = style.merge(meta.style);
                if meta.url.is_some() {
                    url = meta.url.clone();
                }
                if meta.target.is_some() {
                    target = meta.target.clone();
                }
                if meta.code_language.is_some() {
                    code_language = meta.code_language.clone();
                }
                quote_expandable |= meta.quote_expandable;
            }
        }

        let mut content = text[start..end].to_owned();
        if code_blocks.contains(&(start, end)) {
            if !spans.is_empty() {
                content = format!("\n{content}");
            }
            if end < text.len() {
                content = format!("{content}\n");
            }
        }
        if !content.is_empty() {
            spans.push(TextSpan {
                text: content,
                style,
                url,
                target,
                code_language,
                quote_expandable,
            });
        }
    }

    if spans.is_empty() {
        vec![vec![TextSpan::plain(text)]]
    } else {
        vec![spans]
    }
}

fn reactions_from_tl(reactions: &tl::enums::MessageReactions) -> Vec<Reaction> {
    let tl::enums::MessageReactions::Reactions(reactions) = reactions;
    reactions
        .results
        .iter()
        .filter_map(|tl::enums::ReactionCount::Count(rc)| {
            let emoji = match &rc.reaction {
                tl::enums::Reaction::Emoji(e) => e.emoticon.clone(),
                tl::enums::Reaction::CustomEmoji(_) => Reaction::CUSTOM.to_owned(),
                tl::enums::Reaction::Paid => "⭐".to_owned(),
                tl::enums::Reaction::Empty => return None,
            };
            Some(Reaction {
                emoji,
                count: rc.count,
                chosen: rc.chosen_order.is_some(),
            })
        })
        .collect()
}

fn chosen_reactions_from_tl(reactions: &tl::enums::MessageReactions) -> Vec<ReactionKind> {
    let tl::enums::MessageReactions::Reactions(reactions) = reactions;
    reactions
        .results
        .iter()
        .filter(|tl::enums::ReactionCount::Count(rc)| rc.chosen_order.is_some())
        .filter_map(|tl::enums::ReactionCount::Count(rc)| {
            ReactionKind::from_raw(rc.reaction.clone())
        })
        .collect()
}

fn filter_chat_reactions(
    global: Vec<String>,
    allowed: Option<ChatAvailableReactions>,
) -> Vec<String> {
    match allowed {
        None | Some(ChatAvailableReactions::All { .. }) => global,
        Some(ChatAvailableReactions::None) => Vec::new(),
        Some(ChatAvailableReactions::Some(list)) => list
            .into_iter()
            .filter_map(|kind| match kind {
                ReactionKind::Emoji(e) => Some(e),
                ReactionKind::CustomEmoji(_) | ReactionKind::Paid => None,
            })
            .collect(),
    }
}

fn map_inline_result_kind(kind: GrammersInlineKind) -> InlineResultKind {
    match kind {
        GrammersInlineKind::Article | GrammersInlineKind::Other(_) => InlineResultKind::Article,
        GrammersInlineKind::Gif | GrammersInlineKind::Mpeg4Gif => InlineResultKind::Gif,
        GrammersInlineKind::Photo => InlineResultKind::Photo,
        GrammersInlineKind::Video => InlineResultKind::Video,
        GrammersInlineKind::Sticker => InlineResultKind::Sticker,
        GrammersInlineKind::Document => InlineResultKind::Document,
        GrammersInlineKind::Audio => InlineResultKind::Audio,
        GrammersInlineKind::Voice => InlineResultKind::Voice,
        GrammersInlineKind::Contact => InlineResultKind::Contact,
        GrammersInlineKind::Location => InlineResultKind::Location,
        GrammersInlineKind::Venue => InlineResultKind::Venue,
        GrammersInlineKind::Game => InlineResultKind::Game,
    }
}

fn inline_bot_result_from_tl(
    raw: tl::enums::BotInlineResult,
    chat_id: i64,
    transport: Option<&GrammersTransport>,
) -> InlineBotResult {
    match raw {
        tl::enums::BotInlineResult::Result(b) => {
            let kind = map_inline_result_kind(classify_inline_result(&b.r#type, false, None));
            InlineBotResult {
                id: b.id,
                title: b.title.unwrap_or_default(),
                description: b.description.unwrap_or_default(),
                kind,
                preview: None,
                animation: None,
            }
        }
        tl::enums::BotInlineResult::BotInlineMediaResult(b) => {
            let doc = match b.document.as_ref() {
                Some(tl::enums::Document::Document(d)) => Some(d),
                _ => None,
            };
            let kind =
                map_inline_result_kind(classify_inline_result(&b.r#type, b.photo.is_some(), doc));
            let mut preview = None;
            let mut animation = None;
            if let Some(tl::enums::Photo::Photo(p)) = b.photo.as_ref()
                && let Some(m) = media_from_photo(p, chat_id, 0, transport)
            {
                preview = m.thumbnail.or(m.preview);
            }
            if let Some(d) = doc {
                let m = media_from_document(d, chat_id, 0, transport);
                if preview.is_none() {
                    preview = m.thumbnail.or(m.preview);
                }
                if kind == InlineResultKind::Gif {
                    animation = Some(m.file);
                }
            }
            InlineBotResult {
                id: b.id,
                title: b.title.unwrap_or_default(),
                description: b.description.unwrap_or_default(),
                kind,
                preview,
                animation,
            }
        }
    }
}

fn sticker_entry_from_doc(
    doc: &tl::types::Document,
    transport: Option<&GrammersTransport>,
) -> StickerEntry {
    let media = media_from_document(doc, 0, 0, transport);
    let emoji = doc
        .attributes
        .iter()
        .find_map(|attr| match attr {
            tl::enums::DocumentAttribute::Sticker(s) if !s.alt.is_empty() => Some(s.alt.clone()),
            _ => None,
        })
        .unwrap_or_default();

    if let Some(t) = transport {
        t.peers.lock().unwrap().sticker_docs.insert(
            doc.id,
            tl::types::InputDocument {
                id: doc.id,
                access_hash: doc.access_hash,
                file_reference: doc.file_reference.clone(),
            },
        );
    }

    let is_webp = doc.mime_type.eq_ignore_ascii_case("image/webp");
    let preview = media
        .thumbnail
        .clone()
        .or_else(|| is_webp.then(|| media.file.clone()));
    let preview_fallback = is_webp.then(|| media.file.clone());

    StickerEntry {
        id: doc.id,
        file_id: media.file.id,
        width: media.width,
        height: media.height,
        emoji,
        preview,
        preview_fallback,
    }
}

/// What to show in place of media with a self-destruct timer (`ttl_seconds`), or `None` for
/// media without one. Telegram's API terms (§1.4) forbid keeping it from disappearing.
fn self_destructing_label(media: &tl::enums::MessageMedia) -> Option<&'static str> {
    let (kind, is_there) = match media {
        tl::enums::MessageMedia::Photo(photo) => {
            photo.ttl_seconds?;
            let is_there = matches!(photo.photo, Some(tl::enums::Photo::Photo(_)));
            (MediaKind::Photo, is_there)
        }
        tl::enums::MessageMedia::Document(document) => {
            document.ttl_seconds?;
            let kind = if document.round {
                MediaKind::VideoNote
            } else if document.voice {
                MediaKind::Voice
            } else if document.video {
                MediaKind::Video
            } else {
                MediaKind::Document
            };
            let is_there = matches!(document.document, Some(tl::enums::Document::Document(_)));
            (kind, is_there)
        }
        _ => return None,
    };
    Some(if is_there {
        kind.self_destructing_label()
    } else {
        t!("message-self-destructed")
    })
}

/// Converts a Telegram TL [`tl::enums::ReplyMarkup`] into a backend-neutral [`tgrs_core::model::ReplyMarkup`].
fn reply_markup_from_tl(markup: &tl::enums::ReplyMarkup) -> Option<tgrs_core::model::ReplyMarkup> {
    use tgrs_core::model::{InlineButton, InlineButtonAction, ReplyMarkup};
    match markup {
        tl::enums::ReplyMarkup::ReplyInlineMarkup(inline) => {
            let rows = inline
                .rows
                .iter()
                .map(|tl::enums::KeyboardInlineButtonRow::Row(row)| {
                    row.buttons
                        .iter()
                        .filter_map(|tl::enums::KeyboardInlineButton::Button(btn)| {
                            let action = match &btn.r#type {
                                tl::enums::InlineButtonType::Callback(cb) => {
                                    InlineButtonAction::Callback(cb.data.clone())
                                }
                                tl::enums::InlineButtonType::Url(u) => {
                                    InlineButtonAction::Url(u.url.clone())
                                }
                                tl::enums::InlineButtonType::Copy(c) => {
                                    InlineButtonAction::CopyText(c.copy_text.clone())
                                }
                                tl::enums::InlineButtonType::SwitchInline(si) => {
                                    InlineButtonAction::SwitchInline {
                                        query: si.query.clone(),
                                        same_peer: si.same_peer,
                                    }
                                }
                                _ => return None,
                            };
                            Some(InlineButton {
                                text: btn.text.clone(),
                                action,
                            })
                        })
                        .collect::<Vec<_>>()
                })
                .filter(|row| !row.is_empty())
                .collect::<Vec<_>>();
            (!rows.is_empty()).then_some(ReplyMarkup::InlineKeyboard(rows))
        }
        tl::enums::ReplyMarkup::ReplyKeyboardMarkup(kb) => {
            let rows = kb
                .rows
                .iter()
                .map(|tl::enums::KeyboardButtonRow::Row(row)| {
                    row.buttons
                        .iter()
                        .map(|tl::enums::KeyboardButton::Button(b)| b.text.clone())
                        .collect::<Vec<_>>()
                })
                .filter(|row| !row.is_empty())
                .collect::<Vec<_>>();
            (!rows.is_empty()).then_some(ReplyMarkup::ReplyKeyboard {
                rows,
                one_time: kb.single_use,
                placeholder: kb.placeholder.clone().unwrap_or_default(),
            })
        }
        tl::enums::ReplyMarkup::ReplyKeyboardHide(_) => Some(ReplyMarkup::RemoveKeyboard),
        tl::enums::ReplyMarkup::ReplyKeyboardForceReply(_) => None,
    }
}

fn message_from_tl(
    msg: &tl::enums::Message,
    fallback_chat_id: Option<i64>,
    transport: Option<&GrammersTransport>,
) -> Option<(i64, MessageEntry)> {
    match msg {
        tl::enums::Message::Message(m) => {
            let chat_id = fallback_chat_id.unwrap_or_else(|| peer_to_chat_id(&m.peer_id));
            let my_id = transport.map_or(0, GrammersTransport::my_user_id);
            let sender = match &m.from_id {
                Some(tl::enums::Peer::User(u)) => TdMessageSender::User(u.user_id),
                Some(peer) => TdMessageSender::Chat(peer_to_chat_id(peer)),
                None => {
                    if m.out && my_id != 0 {
                        TdMessageSender::User(my_id)
                    } else if chat_id > 0 {
                        TdMessageSender::User(chat_id)
                    } else {
                        TdMessageSender::Chat(chat_id)
                    }
                }
            };

            let self_destructing = m.media.as_ref().and_then(self_destructing_label);
            let mut link_preview: Option<Box<LinkPreview>> = None;
            let mut parsed_contact: Option<tgrs_core::model::MessageContact> = None;
            let parsed_media: Option<Media> = match &m.media {
                // Never a file: what isn't known can't be downloaded, shown or kept.
                _ if self_destructing.is_some() => None,
                Some(tl::enums::MessageMedia::Contact(mc)) => {
                    parsed_contact = Some(tgrs_core::model::MessageContact {
                        phone_number: mc.phone_number.clone(),
                        first_name: mc.first_name.clone(),
                        last_name: mc.last_name.clone(),
                        user_id: mc.user_id,
                    });
                    None
                }
                Some(tl::enums::MessageMedia::Photo(mp)) => match &mp.photo {
                    Some(tl::enums::Photo::Photo(p)) => {
                        media_from_photo(p, chat_id, m.id, transport)
                    }
                    _ => None,
                },
                Some(tl::enums::MessageMedia::Document(md)) => match &md.document {
                    Some(tl::enums::Document::Document(doc)) => {
                        Some(media_from_document(doc, chat_id, m.id, transport))
                    }
                    _ => None,
                },
                Some(tl::enums::MessageMedia::WebPage(mw)) => {
                    if let tl::enums::WebPage::Page(wp) = &mw.webpage {
                        let thumb = match &wp.photo {
                            Some(tl::enums::Photo::Photo(p)) => {
                                media_from_photo(p, chat_id, m.id, transport)
                                    .and_then(|pm| pm.thumbnail.or(pm.preview))
                            }
                            _ => None,
                        };
                        link_preview = Some(Box::new(LinkPreview {
                            url: wp.url.clone(),
                            site_name: wp.site_name.clone().unwrap_or_default(),
                            title: wp.title.clone().unwrap_or_default(),
                            description: wp.description.clone().unwrap_or_default(),
                            thumbnail: thumb,
                            show_large_media: wp.has_large_media || mw.force_large_media,
                        }));
                    }
                    None
                }
                _ => None,
            };

            let mut entry = if let Some(label) = self_destructing {
                let mut lines = vec![vec![TextSpan::plain(label)]];
                lines.extend(format_tl_entities(&m.message, m.entities.as_deref()));
                MessageEntry::from_parts(
                    i64::from(m.id),
                    sender,
                    lines,
                    MessageContentType::Other,
                    None,
                    None,
                    m.date,
                    m.edit_date.is_some(),
                    m.pinned,
                    Vec::new(),
                    false,
                )
            } else if let Some(media) = parsed_media {
                let mut lines = vec![vec![TextSpan::plain(media.summary())]];
                lines.extend(format_tl_entities(&m.message, m.entities.as_deref()));
                MessageEntry::from_parts(
                    i64::from(m.id),
                    sender,
                    lines,
                    MessageContentType::Media(media),
                    link_preview,
                    None,
                    m.date,
                    m.edit_date.is_some(),
                    m.pinned,
                    Vec::new(),
                    !m.noforwards,
                )
            } else if let Some(contact) = parsed_contact.clone() {
                let label = if contact.phone_number.is_empty() {
                    format!("👤 {}", contact.full_name())
                } else {
                    format!("👤 {} · {}", contact.full_name(), contact.phone_number)
                };
                MessageEntry::from_parts(
                    i64::from(m.id),
                    sender,
                    vec![vec![TextSpan::plain(label)]],
                    MessageContentType::Other,
                    None,
                    None,
                    m.date,
                    m.edit_date.is_some(),
                    m.pinned,
                    Vec::new(),
                    !m.noforwards,
                )
                .with_contact(Some(contact))
            } else {
                let styled = format_tl_entities(&m.message, m.entities.as_deref());
                let mut e = MessageEntry::from_parts(
                    i64::from(m.id),
                    sender,
                    if styled.is_empty() {
                        vec![vec![TextSpan::plain("")]]
                    } else {
                        styled
                    },
                    MessageContentType::Text,
                    link_preview,
                    None,
                    m.date,
                    m.edit_date.is_some(),
                    m.pinned,
                    Vec::new(),
                    !m.noforwards,
                );
                e.set_is_edited(m.edit_date.is_some());
                e
            };
            if let Some(grouped_id) = m.grouped_id {
                entry = entry.with_media_album_id(Some(grouped_id));
            }
            if let Some(markup) = m.reply_markup.as_ref().and_then(reply_markup_from_tl) {
                entry = entry.with_reply_markup(Some(markup));
            }
            if let Some(tl::enums::MessageReplyHeader::Header(rh)) = &m.reply_to
                && let Some(reply_id) = rh.reply_to_msg_id
            {
                entry.set_reply_to(Some(TdMessageReplyTo::Message(TdMessageReplyToMessage {
                    chat_id,
                    message_id: i64::from(reply_id),
                    quote: rh.quote_text.clone().filter(|s| !s.is_empty()),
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
            if let Some(reactions) = &m.reactions {
                if let Some(t) = transport {
                    let tl::enums::MessageReactions::Reactions(raw) = reactions;
                    if !raw.min {
                        t.peers.lock().unwrap().chosen_reactions.insert(
                            (chat_id, i64::from(m.id)),
                            chosen_reactions_from_tl(reactions),
                        );
                    }
                }
                entry.set_reactions(reactions_from_tl(reactions));
            }
            let expires_at = m.ttl_period.map(|period| m.date.saturating_add(period));
            Some((chat_id, entry.with_expires_at(expires_at)))
        }
        tl::enums::Message::Service(s) => {
            let chat_id = fallback_chat_id.unwrap_or_else(|| peer_to_chat_id(&s.peer_id));
            let my_id = transport.map_or(0, GrammersTransport::my_user_id);
            let sender = match &s.from_id {
                Some(tl::enums::Peer::User(u)) => TdMessageSender::User(u.user_id),
                Some(peer) => TdMessageSender::Chat(peer_to_chat_id(peer)),
                None => {
                    if s.out && my_id != 0 {
                        TdMessageSender::User(my_id)
                    } else {
                        TdMessageSender::Chat(chat_id)
                    }
                }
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
        .filter_map(|m| message_from_tl(m, Some(chat_id), Some(transport)).map(|(_, e)| e))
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
        .filter_map(|m| message_from_tl(m, None, Some(transport)))
        .collect()
}

fn guess_mime_type(path: &std::path::Path) -> &'static str {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return "application/octet-stream";
    };
    match ext.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "svg" => "image/svg+xml",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "mkv" => "video/x-matroska",
        "mp3" => "audio/mpeg",
        "ogg" | "oga" => "audio/ogg",
        "opus" => "audio/opus",
        "flac" => "audio/flac",
        "wav" => "audio/wav",
        "pdf" => "application/pdf",
        "txt" | "md" | "rs" | "toml" => "text/plain",
        "json" => "application/json",
        "zip" => "application/zip",
        "tar" => "application/x-tar",
        "gz" => "application/gzip",
        "zst" => "application/zstd",
        "7z" => "application/x-7z-compressed",
        _ => "application/octet-stream",
    }
}

fn build_uploaded_input_media(
    path: &str,
    uploaded: grammers_client::media::Uploaded,
    as_photo: bool,
    spoiler: bool,
) -> tl::enums::InputMedia {
    if as_photo {
        tl::enums::InputMedia::UploadedPhoto(tl::types::InputMediaUploadedPhoto {
            spoiler,
            live_photo: false,
            file: uploaded.raw,
            stickers: None,
            ttl_seconds: None,
            video: None,
        })
    } else {
        let p = std::path::Path::new(path);
        let file_name = p
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| !n.is_empty())
            .unwrap_or("file")
            .to_owned();
        let mime_type = guess_mime_type(p).to_owned();
        tl::enums::InputMedia::UploadedDocument(tl::types::InputMediaUploadedDocument {
            nosound_video: false,
            force_file: true,
            spoiler,
            file: uploaded.raw,
            thumb: None,
            mime_type,
            attributes: vec![tl::types::DocumentAttributeFilename { file_name }.into()],
            stickers: None,
            video_cover: None,
            video_timestamp: None,
            ttl_seconds: None,
        })
    }
}

fn extract_sent_message_ids(updates: &tl::enums::Updates, random_ids: &[i64]) -> Vec<Option<i64>> {
    if let tl::enums::Updates::Updates(u) = updates {
        let map: HashMap<i64, i64> = u
            .updates
            .iter()
            .filter_map(|upd| match upd {
                tl::enums::Update::MessageId(m) => Some((m.random_id, i64::from(m.id))),
                _ => None,
            })
            .collect();
        return random_ids.iter().map(|rid| map.get(rid).copied()).collect();
    }
    vec![extract_sent_message_id(updates); random_ids.len()]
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

fn auth_challenge_for_sent_code(
    kind: &tl::enums::auth::SentCodeType,
) -> (AuthChallenge, Option<EmailAuthKind>) {
    match kind {
        tl::enums::auth::SentCodeType::SetUpEmailRequired(_) => {
            (AuthChallenge::NeedEmailAddress, Some(EmailAuthKind::Setup))
        }
        tl::enums::auth::SentCodeType::EmailCode(_) => {
            (AuthChallenge::NeedEmailCode, Some(EmailAuthKind::LoginCode))
        }
        _ => (AuthChallenge::NeedCode, None),
    }
}

#[derive(Debug, PartialEq)]
enum LeaveTarget {
    Channel(tl::enums::InputChannel),
    BasicGroup(i64),
    PrivateChat,
}

fn leave_target(chat_id: i64, channel: Option<tl::enums::InputChannel>) -> LeaveTarget {
    if let Some(ch) = channel {
        LeaveTarget::Channel(ch)
    } else if chat_id < 0 {
        LeaveTarget::BasicGroup(-chat_id)
    } else {
        LeaveTarget::PrivateChat
    }
}

fn decode_report_option(option_id: &str) -> Result<Vec<u8>, ClientError> {
    if option_id.is_empty() {
        return Ok(Vec::new());
    }
    STANDARD
        .decode(option_id)
        .map_err(|_| ClientError::new(400, "REPORT_OPTION_INVALID"))
}

fn is_report_needs_messages_error(err: &ClientError) -> bool {
    matches!(err.message.as_str(), "MESSAGE_IDS_EMPTY" | "MSG_ID_INVALID")
}

fn report_step_from_tl(result: tl::enums::ReportResult) -> ReportStep {
    match result {
        tl::enums::ReportResult::Reported => ReportStep::Done,
        tl::enums::ReportResult::ChooseOption(c) => ReportStep::ChooseOption {
            title: c.title,
            options: c
                .options
                .into_iter()
                .map(|tl::enums::MessageReportOption::Option(o)| ReportOption {
                    id: STANDARD.encode(&o.option),
                    text: o.text,
                })
                .collect(),
        },
        tl::enums::ReportResult::AddComment(c) => ReportStep::WriteText {
            option_id: STANDARD.encode(&c.option),
            optional: c.optional,
        },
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

fn privacy_rules_from_tl(tl_rules: &[tl::enums::PrivacyRule]) -> PrivacyRules {
    let mut rules = PrivacyRules {
        audience: Audience::Nobody,
        ..PrivacyRules::default()
    };
    let mut everybody = false;
    let mut contacts = false;
    for rule in tl_rules {
        match rule {
            tl::enums::PrivacyRule::PrivacyValueAllowAll => everybody = true,
            tl::enums::PrivacyRule::PrivacyValueAllowContacts => contacts = true,
            tl::enums::PrivacyRule::PrivacyValueDisallowAll
            | tl::enums::PrivacyRule::PrivacyValueAllowCloseFriends => {}
            tl::enums::PrivacyRule::PrivacyValueAllowUsers(r) => {
                rules.always_users.extend(&r.users);
            }
            tl::enums::PrivacyRule::PrivacyValueAllowChatParticipants(r) => {
                rules.always_chats.extend(&r.chats);
            }
            tl::enums::PrivacyRule::PrivacyValueDisallowUsers(r) => {
                rules.never_users.extend(&r.users);
            }
            tl::enums::PrivacyRule::PrivacyValueDisallowChatParticipants(r) => {
                rules.never_chats.extend(&r.chats);
            }
            tl::enums::PrivacyRule::PrivacyValueAllowBots => {
                rules.other.push(OtherPrivacyRule::AllowBots);
            }
            tl::enums::PrivacyRule::PrivacyValueDisallowBots => {
                rules.other.push(OtherPrivacyRule::RestrictBots);
            }
            tl::enums::PrivacyRule::PrivacyValueDisallowContacts => {
                rules.other.push(OtherPrivacyRule::RestrictContacts);
            }
            tl::enums::PrivacyRule::PrivacyValueAllowPremium => {
                rules.other.push(OtherPrivacyRule::AllowPremiumUsers);
            }
        }
    }
    rules.audience = if everybody {
        Audience::Everybody
    } else if contacts {
        Audience::Contacts
    } else {
        Audience::Nobody
    };
    rules
}

fn privacy_chat_id_to_raw(chat_id: i64) -> i64 {
    bot_api_channel_id(chat_id).unwrap_or_else(|| chat_id.unsigned_abs() as i64)
}

fn privacy_rules_to_tl(
    rules_in: &PrivacyRules,
    resolve_user: impl Fn(i64) -> tl::enums::InputUser,
) -> Vec<tl::enums::InputPrivacyRule> {
    let mut rules = Vec::new();
    if !rules_in.never_users.is_empty() {
        rules.push(tl::enums::InputPrivacyRule::InputPrivacyValueDisallowUsers(
            tl::types::InputPrivacyValueDisallowUsers {
                users: rules_in
                    .never_users
                    .iter()
                    .copied()
                    .map(&resolve_user)
                    .collect(),
            },
        ));
    }
    if !rules_in.never_chats.is_empty() {
        rules.push(
            tl::enums::InputPrivacyRule::InputPrivacyValueDisallowChatParticipants(
                tl::types::InputPrivacyValueDisallowChatParticipants {
                    chats: rules_in
                        .never_chats
                        .iter()
                        .copied()
                        .map(privacy_chat_id_to_raw)
                        .collect(),
                },
            ),
        );
    }
    if !rules_in.always_users.is_empty() {
        rules.push(tl::enums::InputPrivacyRule::InputPrivacyValueAllowUsers(
            tl::types::InputPrivacyValueAllowUsers {
                users: rules_in
                    .always_users
                    .iter()
                    .copied()
                    .map(&resolve_user)
                    .collect(),
            },
        ));
    }
    if !rules_in.always_chats.is_empty() {
        rules.push(
            tl::enums::InputPrivacyRule::InputPrivacyValueAllowChatParticipants(
                tl::types::InputPrivacyValueAllowChatParticipants {
                    chats: rules_in
                        .always_chats
                        .iter()
                        .copied()
                        .map(privacy_chat_id_to_raw)
                        .collect(),
                },
            ),
        );
    }
    for other in &rules_in.other {
        rules.push(match other {
            OtherPrivacyRule::AllowBots => tl::enums::InputPrivacyRule::InputPrivacyValueAllowBots,
            OtherPrivacyRule::RestrictBots => {
                tl::enums::InputPrivacyRule::InputPrivacyValueDisallowBots
            }
            OtherPrivacyRule::RestrictContacts => {
                tl::enums::InputPrivacyRule::InputPrivacyValueDisallowContacts
            }
            OtherPrivacyRule::AllowPremiumUsers => {
                tl::enums::InputPrivacyRule::InputPrivacyValueAllowPremium
            }
        });
    }
    rules.push(match rules_in.audience {
        Audience::Everybody => tl::enums::InputPrivacyRule::InputPrivacyValueAllowAll,
        Audience::Contacts => tl::enums::InputPrivacyRule::InputPrivacyValueAllowContacts,
        Audience::Nobody => tl::enums::InputPrivacyRule::InputPrivacyValueDisallowAll,
    });
    rules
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
        let tl_user = tl_user(42);
        let u = user_from_tl(&tl_user);
        assert_eq!(u.id, 42);
        assert_eq!(u.full_name(), "Alice Liddell");
        assert!(u.status.is_online());
        assert_eq!(u.active_usernames, vec!["alice"]);
    }

    #[test]
    fn outgoing_dm_and_photo_media_register_files_and_sender() {
        let params = ClientParams {
            backend: tgrs_core::client::BackendKind::Grammers,
            api_id: 1,
            api_hash: "test-hash".into(),
            database_dir: std::path::PathBuf::from("/tmp/tgrs-test-unused"),
            database_encryption_key: String::new(),
            use_file_database: true,
            use_chat_info_database: true,
            use_message_database: true,
            use_test_dc: true,
            system_language_code: "en".into(),
            device_model: "Linux".into(),
            system_version: "Linux".into(),
            application_version: "0.3.0".into(),
            proxy: None,
        };
        let transport = GrammersTransport::new(params, EngineDb::memory());
        transport.set_my_user_id(777);

        let base_msg = |id: i32, out: bool, media: Option<tl::enums::MessageMedia>| {
            tl::enums::Message::Message(tl::types::Message {
                out,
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
                id,
                from_id: None,
                from_boosts_applied: None,
                from_rank: None,
                peer_id: tl::enums::Peer::User(tl::types::PeerUser { user_id: 999 }),
                saved_peer_id: None,
                fwd_from: None,
                via_bot_id: None,
                via_business_bot_id: None,
                guestchat_via_from: None,
                reply_to: None,
                date: 1_700_000_000,
                message: "hello photo".into(),
                media,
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
        };

        // Outgoing DM without from_id must belong to my_user_id (777), not friend (999).
        let (cid, outgoing) = message_from_tl(&base_msg(1, true, None), None, Some(&transport))
            .expect("parsed outgoing");
        assert_eq!(cid, 999);
        assert_eq!(outgoing.sender(), TdMessageSender::User(777));

        // Incoming DM without from_id belongs to friend (999).
        let (_, incoming) = message_from_tl(&base_msg(2, false, None), None, Some(&transport))
            .expect("parsed incoming");
        assert_eq!(incoming.sender(), TdMessageSender::User(999));

        // Photo media with stripped thumb registers full + thumb file_ids and decodes valid JPEG.
        let photo_media = tl::enums::MessageMedia::Photo(tl::types::MessageMediaPhoto {
            spoiler: false,
            live_photo: false,
            photo: Some(tl::enums::Photo::Photo(tl::types::Photo {
                has_stickers: false,
                id: 5555,
                access_hash: 1234,
                file_reference: vec![1, 2, 3],
                date: 1_700_000_000,
                sizes: vec![
                    tl::enums::PhotoSize::PhotoStrippedSize(tl::types::PhotoStrippedSize {
                        r#type: "i".into(),
                        bytes: vec![0x01, 20, 30, 0xaa, 0xbb],
                    }),
                    tl::enums::PhotoSize::Size(tl::types::PhotoSize {
                        r#type: "m".into(),
                        w: 320,
                        h: 240,
                        size: 12_000,
                    }),
                    tl::enums::PhotoSize::Size(tl::types::PhotoSize {
                        r#type: "y".into(),
                        w: 1280,
                        h: 960,
                        size: 95_000,
                    }),
                ],
                video_sizes: None,
                dc_id: 2,
            })),
            ttl_seconds: None,
            video: None,
        });

        let (_, with_photo) = message_from_tl(
            &base_msg(3, true, Some(photo_media)),
            None,
            Some(&transport),
        )
        .expect("parsed photo");
        assert_eq!(with_photo.sender(), TdMessageSender::User(777));
        assert_eq!(with_photo.caption().as_deref(), Some("hello photo"));
        let media = with_photo.media().expect("has media");
        assert_eq!(media.kind, MediaKind::Photo);
        assert_eq!(media.width, 1280);
        assert_eq!(media.height, 960);
        let mini_b64 = media.minithumbnail.as_deref().expect("has minithumbnail");
        let mini_jpeg = STANDARD.decode(mini_b64).expect("valid base64");
        assert_eq!(&mini_jpeg[..3], &[0xff, 0xd8, 0xff]);
        assert_eq!(&mini_jpeg[mini_jpeg.len() - 2..], &[0xff, 0xd9]);
        let thumb = media.thumbnail.as_ref().expect("has thumbnail");
        assert!(
            transport
                .peers
                .lock()
                .unwrap()
                .files
                .contains_key(&media.file.id)
        );
        assert!(
            transport
                .peers
                .lock()
                .unwrap()
                .files
                .contains_key(&thumb.id)
        );
    }

    pub(super) fn tl_user(id: i64) -> tl::types::User {
        tl::types::User {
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
            id,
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
        }
    }

    pub(super) fn offline_transport() -> GrammersTransport {
        let params = ClientParams {
            backend: tgrs_core::client::BackendKind::Grammers,
            api_id: 1,
            api_hash: "test-hash".into(),
            database_dir: std::path::PathBuf::from("/tmp/tgrs-test-unused"),
            database_encryption_key: String::new(),
            use_file_database: true,
            use_chat_info_database: true,
            use_message_database: true,
            use_test_dc: true,
            system_language_code: "en".into(),
            device_model: "Linux".into(),
            system_version: "Linux".into(),
            application_version: "0.3.0".into(),
            proxy: None,
        };
        let transport = GrammersTransport::new(params, EngineDb::memory());
        transport.set_my_user_id(777);
        transport
    }

    /// A message with a text and nothing else, to change from.
    pub(super) fn tl_message(id: i32, peer: tl::enums::Peer) -> tl::types::Message {
        tl::types::Message {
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
            id,
            from_id: None,
            from_boosts_applied: None,
            from_rank: None,
            peer_id: peer,
            saved_peer_id: None,
            fwd_from: None,
            via_bot_id: None,
            via_business_bot_id: None,
            guestchat_via_from: None,
            reply_to: None,
            date: 1_700_000_000,
            message: "hello".into(),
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
        }
    }

    fn tl_photo() -> tl::enums::Photo {
        tl::enums::Photo::Photo(tl::types::Photo {
            has_stickers: false,
            id: 5555,
            access_hash: 1234,
            file_reference: vec![1, 2, 3],
            date: 1_700_000_000,
            sizes: vec![
                tl::enums::PhotoSize::PhotoStrippedSize(tl::types::PhotoStrippedSize {
                    r#type: "i".into(),
                    bytes: vec![0x01, 20, 30, 0xaa, 0xbb],
                }),
                tl::enums::PhotoSize::Size(tl::types::PhotoSize {
                    r#type: "y".into(),
                    w: 1280,
                    h: 960,
                    size: 95_000,
                }),
            ],
            video_sizes: None,
            dc_id: 2,
        })
    }

    fn tl_document() -> tl::enums::Document {
        tl::enums::Document::Document(tl::types::Document {
            id: 6666,
            access_hash: 1234,
            file_reference: vec![1, 2, 3],
            date: 1_700_000_000,
            mime_type: "video/mp4".into(),
            size: 95_000,
            thumbs: None,
            video_thumbs: None,
            dc_id: 2,
            attributes: Vec::new(),
        })
    }

    #[test]
    fn self_destructing_media_is_a_text_and_never_a_file() {
        // Regression: `ttl_seconds` was ignored, so tgrs showed, downloaded and kept such media.
        const VIEW_ONCE: i32 = 0x7fff_ffff;
        let photo = |photo, ttl_seconds| {
            tl::enums::MessageMedia::Photo(tl::types::MessageMediaPhoto {
                spoiler: false,
                live_photo: false,
                photo,
                ttl_seconds,
                video: None,
            })
        };
        let document = |document, video, round, voice| {
            tl::enums::MessageMedia::Document(tl::types::MessageMediaDocument {
                nopremium: false,
                spoiler: false,
                video,
                round,
                voice,
                document,
                alt_documents: None,
                video_cover: None,
                video_timestamp: None,
                ttl_seconds: Some(VIEW_ONCE),
            })
        };
        let file = || Some(tl_document());
        let cases = [
            (photo(Some(tl_photo()), Some(10)), "Self-destructing photo:"),
            (
                document(file(), true, false, false),
                "Self-destructing video:",
            ),
            (
                document(file(), true, true, false),
                "Self-destructing video message:",
            ),
            (
                document(file(), false, false, true),
                "Self-destructing voice message:",
            ),
            (
                document(file(), false, false, false),
                "Self-destructing file:",
            ),
            (photo(None, Some(10)), "Self-destructed media"),
            (document(None, true, false, false), "Self-destructed media"),
        ];
        let transport = offline_transport();
        let peer = || tl::enums::Peer::User(tl::types::PeerUser { user_id: 999 });
        let convert = |media| {
            let message = tl::types::Message {
                media: Some(media),
                ..tl_message(1, peer())
            };
            let message = tl::enums::Message::Message(message);
            message_from_tl(&message, None, Some(&transport)).unwrap().1
        };
        for (media, label) in cases {
            let entry = convert(media);
            assert_eq!(entry.media(), None, "{label}");
            assert_eq!(entry.content_type(), &MessageContentType::Other);
            assert!(!entry.can_be_forwarded(), "{label}");
            let text = entry.message_content_to_string();
            assert!(text.starts_with(label), "{text}");
            assert!(text.ends_with("\nhello"), "the caption stays: {text}");
        }
        assert!(transport.peers.lock().unwrap().files.is_empty());

        assert!(convert(photo(Some(tl_photo()), None)).media().is_some());
        assert!(!transport.peers.lock().unwrap().files.is_empty());
    }

    #[test]
    fn an_auto_delete_timer_sets_when_a_message_expires() {
        let peer = || tl::enums::Peer::User(tl::types::PeerUser { user_id: 999 });
        let expires_at = |ttl_period| {
            let message = tl::types::Message {
                ttl_period,
                ..tl_message(1, peer())
            };
            let message = tl::enums::Message::Message(message);
            message_from_tl(&message, None, None)
                .unwrap()
                .1
                .expires_at()
        };
        assert_eq!(expires_at(None), None);
        assert_eq!(expires_at(Some(86_400)), Some(1_700_086_400));
        assert_eq!(expires_at(Some(i32::MAX)), Some(i32::MAX));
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
            .filter_map(|m| message_from_tl(m, Some(100), None).map(|(_, e)| e))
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

    #[test]
    fn privacy_rules_from_tl_parses_audience_exceptions_and_other_rules() {
        let parsed = privacy_rules_from_tl(&[
            tl::enums::PrivacyRule::PrivacyValueDisallowUsers(
                tl::types::PrivacyValueDisallowUsers {
                    users: vec![10, 20],
                },
            ),
            tl::enums::PrivacyRule::PrivacyValueAllowUsers(tl::types::PrivacyValueAllowUsers {
                users: vec![30],
            }),
            tl::enums::PrivacyRule::PrivacyValueAllowChatParticipants(
                tl::types::PrivacyValueAllowChatParticipants { chats: vec![500] },
            ),
            tl::enums::PrivacyRule::PrivacyValueDisallowChatParticipants(
                tl::types::PrivacyValueDisallowChatParticipants { chats: vec![600] },
            ),
            tl::enums::PrivacyRule::PrivacyValueAllowPremium,
            tl::enums::PrivacyRule::PrivacyValueDisallowBots,
            tl::enums::PrivacyRule::PrivacyValueAllowContacts,
        ]);
        assert_eq!(parsed.audience, Audience::Contacts);
        assert_eq!(parsed.never_users, vec![10, 20]);
        assert_eq!(parsed.always_users, vec![30]);
        assert_eq!(parsed.always_chats, vec![500]);
        assert_eq!(parsed.never_chats, vec![600]);
        assert_eq!(
            parsed.other,
            vec![
                OtherPrivacyRule::AllowPremiumUsers,
                OtherPrivacyRule::RestrictBots,
            ]
        );

        let nobody = privacy_rules_from_tl(&[tl::enums::PrivacyRule::PrivacyValueDisallowAll]);
        assert_eq!(nobody.audience, Audience::Nobody);
    }

    #[test]
    fn privacy_rules_to_tl_preserves_nobody_and_exceptions_with_cached_hashes() {
        let transport = offline_transport();
        let mut peer = tl_user(10);
        peer.is_self = false;
        transport.remember_users(&[tl::enums::User::User(peer)]);

        let rules = PrivacyRules {
            audience: Audience::Nobody,
            always_users: vec![10],
            always_chats: vec![-1_000_000_000_500],
            never_users: vec![777],
            never_chats: vec![-600],
            other: vec![
                OtherPrivacyRule::AllowBots,
                OtherPrivacyRule::RestrictContacts,
                OtherPrivacyRule::AllowPremiumUsers,
            ],
        };
        let encoded = privacy_rules_to_tl(&rules, |uid| transport.resolve_input_user(uid));
        assert!(
            !encoded
                .iter()
                .any(|r| matches!(r, tl::enums::InputPrivacyRule::InputPrivacyValueAllowAll)),
            "Nobody must never serialize as AllowAll: {encoded:?}"
        );
        assert!(matches!(
            encoded.last(),
            Some(tl::enums::InputPrivacyRule::InputPrivacyValueDisallowAll)
        ));
        // User 777 is `me` (from offline_transport), so it resolves to UserSelf.
        assert!(matches!(
            &encoded[0],
            tl::enums::InputPrivacyRule::InputPrivacyValueDisallowUsers(u)
                if u.users == vec![tl::enums::InputUser::UserSelf]
        ));
        // Chat -600 resolves to positive raw chat id 600.
        assert!(matches!(
            &encoded[1],
            tl::enums::InputPrivacyRule::InputPrivacyValueDisallowChatParticipants(c)
                if c.chats == vec![600]
        ));
        // User 10 has cached access_hash 99.
        assert!(matches!(
            &encoded[2],
            tl::enums::InputPrivacyRule::InputPrivacyValueAllowUsers(u)
                if u.users == vec![tl::enums::InputUser::User(tl::types::InputUser {
                    user_id: 10,
                    access_hash: 99,
                })]
        ));
        // Channel -1000000000500 resolves to raw channel id 500.
        assert!(matches!(
            &encoded[3],
            tl::enums::InputPrivacyRule::InputPrivacyValueAllowChatParticipants(c)
                if c.chats == vec![500]
        ));
    }

    #[test]
    fn report_step_conversion_and_option_decoding_handle_all_steps() {
        let choose = report_step_from_tl(tl::enums::ReportResult::ChooseOption(
            tl::types::ReportResultChooseOption {
                title: "Why report?".into(),
                options: vec![tl::enums::MessageReportOption::Option(
                    tl::types::MessageReportOption {
                        text: "Spam".into(),
                        option: vec![0x01, 0x02, 0x03],
                    },
                )],
            },
        ));
        let encoded_id = match choose {
            ReportStep::ChooseOption { title, options } => {
                assert_eq!(title, "Why report?");
                assert_eq!(options.len(), 1);
                assert_eq!(options[0].text, "Spam");
                options[0].id.clone()
            }
            other => panic!("expected ChooseOption, got {other:?}"),
        };
        assert_eq!(decode_report_option(&encoded_id).unwrap(), vec![1, 2, 3]);
        assert!(decode_report_option("").unwrap().is_empty());
        assert_eq!(
            decode_report_option("!!!not-base64!!!").unwrap_err().code,
            400
        );

        let comment = report_step_from_tl(tl::enums::ReportResult::AddComment(
            tl::types::ReportResultAddComment {
                optional: true,
                option: vec![0xaa, 0xbb],
            },
        ));
        assert_eq!(
            comment,
            ReportStep::WriteText {
                option_id: STANDARD.encode([0xaa, 0xbb]),
                optional: true,
            }
        );
        assert_eq!(
            report_step_from_tl(tl::enums::ReportResult::Reported),
            ReportStep::Done
        );
        assert!(is_report_needs_messages_error(&ClientError::new(
            400,
            "MESSAGE_IDS_EMPTY"
        )));
    }

    #[test]
    fn leave_target_distinguishes_channels_basic_groups_and_private_chats() {
        let ch = tl::enums::InputChannel::Channel(tl::types::InputChannel {
            channel_id: 42,
            access_hash: 7,
        });
        assert_eq!(
            leave_target(-1_000_000_000_042, Some(ch.clone())),
            LeaveTarget::Channel(ch)
        );
        assert_eq!(leave_target(-555, None), LeaveTarget::BasicGroup(555));
        assert_eq!(leave_target(999, None), LeaveTarget::PrivateChat);
    }

    #[test]
    fn sent_code_type_routes_email_setup_and_email_code_challenges() {
        let setup = tl::enums::auth::SentCodeType::SetUpEmailRequired(
            tl::types::auth::SentCodeTypeSetUpEmailRequired {
                apple_signin_allowed: false,
                google_signin_allowed: false,
            },
        );
        assert_eq!(
            auth_challenge_for_sent_code(&setup),
            (AuthChallenge::NeedEmailAddress, Some(EmailAuthKind::Setup))
        );

        let email =
            tl::enums::auth::SentCodeType::EmailCode(tl::types::auth::SentCodeTypeEmailCode {
                apple_signin_allowed: false,
                google_signin_allowed: false,
                email_pattern: "a***@example.com".into(),
                length: 6,
                reset_available_period: None,
                reset_pending_date: None,
            });
        assert_eq!(
            auth_challenge_for_sent_code(&email),
            (AuthChallenge::NeedEmailCode, Some(EmailAuthKind::LoginCode))
        );

        let app =
            tl::enums::auth::SentCodeType::App(tl::types::auth::SentCodeTypeApp { length: 5 });
        assert_eq!(
            auth_challenge_for_sent_code(&app),
            (AuthChallenge::NeedCode, None)
        );
    }

    #[test]
    fn format_tl_entities_matches_tdlib_styles_and_utf16_emoji_offsets() {
        let text = "Hi 🦀 bold italic strike secret link @alice";
        // "Hi " = 3 u16, "🦀" = 2 u16, " " = 1 u16 -> "bold" at u16 6..10
        let entities: Vec<tl::enums::MessageEntity> = vec![
            tl::types::MessageEntityBold {
                offset: 6,
                length: 4,
            }
            .into(),
            tl::types::MessageEntityItalic {
                offset: 11,
                length: 6,
            }
            .into(),
            tl::types::MessageEntityStrike {
                offset: 18,
                length: 6,
            }
            .into(),
            tl::types::MessageEntitySpoiler {
                offset: 25,
                length: 6,
            }
            .into(),
            tl::types::MessageEntityTextUrl {
                offset: 32,
                length: 4,
                url: "https://example.com".into(),
            }
            .into(),
            tl::types::MessageEntityMention {
                offset: 37,
                length: 6,
            }
            .into(),
        ];

        let lines = format_tl_entities(text, Some(&entities));
        assert_eq!(lines.len(), 1);
        let spans = &lines[0];
        assert!(
            spans
                .iter()
                .any(|s| s.text == "bold" && s.style == TextStyle::BOLD)
        );
        assert!(
            spans
                .iter()
                .any(|s| s.text == "italic" && s.style == TextStyle::ITALIC)
        );
        assert!(
            spans
                .iter()
                .any(|s| s.text == "strike" && s.style == TextStyle::STRIKETHROUGH)
        );
        assert!(
            spans
                .iter()
                .any(|s| s.text == "secret" && s.style == TextStyle::SPOILER)
        );
        assert!(spans.iter().any(|s| {
            s.text == "link"
                && s.style == TextStyle::LINK
                && s.url.as_deref() == Some("https://example.com")
        }));
        assert!(
            spans
                .iter()
                .any(|s| s.text == "@alice" && s.style == TextStyle::MENTION)
        );
    }

    #[test]
    fn parse_outgoing_markdown_and_format_roundtrip() {
        let (plain, entities) =
            parse_outgoing_markdown("Hello **🦀** __em__ `code` [site](https://t.me) ||shh||");
        assert_eq!(plain, "Hello 🦀 em code site shh");
        let entities = entities.expect("expected entities");
        let lines = format_tl_entities(&plain, Some(&entities));
        let spans = &lines[0];
        assert!(
            spans
                .iter()
                .any(|s| s.text == "🦀" && s.style == TextStyle::BOLD)
        );
        assert!(
            spans
                .iter()
                .any(|s| s.text == "em" && s.style == TextStyle::ITALIC)
        );
        assert!(
            spans
                .iter()
                .any(|s| s.text == "code" && s.style == TextStyle::CODE)
        );
        assert!(spans.iter().any(|s| {
            s.text == "site"
                && s.style == TextStyle::LINK
                && s.url.as_deref() == Some("https://t.me")
        }));
        assert!(
            spans
                .iter()
                .any(|s| s.text == "shh" && s.style == TextStyle::SPOILER)
        );
    }

    #[test]
    fn mime_type_and_album_message_id_extraction() {
        assert_eq!(
            guess_mime_type(std::path::Path::new("pic.JPG")),
            "image/jpeg"
        );
        assert_eq!(
            guess_mime_type(std::path::Path::new("clip.mp4")),
            "video/mp4"
        );
        assert_eq!(
            guess_mime_type(std::path::Path::new("doc.pdf")),
            "application/pdf"
        );
        assert_eq!(
            guess_mime_type(std::path::Path::new("noext")),
            "application/octet-stream"
        );

        let updates = tl::enums::Updates::Updates(tl::types::Updates {
            updates: vec![
                tl::types::UpdateMessageId {
                    id: 101,
                    random_id: 1,
                }
                .into(),
                tl::types::UpdateMessageId {
                    id: 102,
                    random_id: 2,
                }
                .into(),
            ],
            users: vec![],
            chats: vec![],
            date: 0,
            seq: 0,
        });
        assert_eq!(
            extract_sent_message_ids(&updates, &[2, 1, 99]),
            vec![Some(102), Some(101), None]
        );
    }

    #[test]
    fn birthday_basic_group_members_and_dialog_cursor_pagination() {
        let b_no_year: tl::enums::Birthday = tl::types::Birthday {
            day: 5,
            month: 9,
            year: None,
        }
        .into();
        assert_eq!(format_tl_birthday(&b_no_year), "05.09");
        let b_year: tl::enums::Birthday = tl::types::Birthday {
            day: 12,
            month: 3,
            year: Some(1995),
        }
        .into();
        assert_eq!(format_tl_birthday(&b_year), "12.03.1995");

        let participants = tl::enums::ChatParticipants::Participants(tl::types::ChatParticipants {
            chat_id: 1,
            participants: vec![
                tl::types::ChatParticipantCreator {
                    user_id: 10,
                    rank: None,
                }
                .into(),
                tl::types::ChatParticipantAdmin {
                    user_id: 20,
                    inviter_id: 10,
                    date: 0,
                    rank: None,
                }
                .into(),
                tl::types::ChatParticipant {
                    user_id: 30,
                    inviter_id: 10,
                    date: 0,
                    rank: None,
                }
                .into(),
            ],
            version: 1,
        });
        let members = basic_group_members_from_tl(&participants);
        assert_eq!(members.len(), 3);
        assert_eq!(members[0].user_id, 10);
        assert!(members[0].role.is_some());
        assert_eq!(members[1].user_id, 20);
        assert!(members[1].role.is_some());
        assert_eq!(members[2].user_id, 30);
        assert!(members[2].role.is_none());

        let msg = MessageEntry::plain(55, TdMessageSender::User(1), "hi", 1_700_000_000);
        let chat = ChatRecord {
            id: 42,
            title: "Alice".into(),
            peer: ChatPeerKind::Private { user_id: 42 },
            last_message: Some(msg),
            ..ChatRecord::default()
        };
        let slice_cursor = compute_next_dialog_cursor(true, std::slice::from_ref(&chat), |_| {
            tl::enums::InputPeer::Empty
        });
        assert!(!slice_cursor.exhausted);
        assert_eq!(slice_cursor.offset_date, 1_700_000_000);
        assert_eq!(slice_cursor.offset_id, 55);

        let done_cursor = compute_next_dialog_cursor(false, std::slice::from_ref(&chat), |_| {
            tl::enums::InputPeer::Empty
        });
        assert!(done_cursor.exhausted);
    }

    #[test]
    fn reactions_custom_paid_and_chat_allowed_filter() {
        let raw = tl::enums::MessageReactions::Reactions(tl::types::MessageReactions {
            min: false,
            can_see_list: true,
            reactions_as_tags: false,
            results: vec![
                tl::types::ReactionCount {
                    chosen_order: Some(0),
                    reaction: tl::types::ReactionEmoji {
                        emoticon: "👍".into(),
                    }
                    .into(),
                    count: 3,
                }
                .into(),
                tl::types::ReactionCount {
                    chosen_order: Some(1),
                    reaction: tl::types::ReactionCustomEmoji { document_id: 999 }.into(),
                    count: 2,
                }
                .into(),
                tl::types::ReactionCount {
                    chosen_order: None,
                    reaction: tl::enums::Reaction::Paid,
                    count: 5,
                }
                .into(),
            ],
            recent_reactions: None,
            top_reactors: None,
        });

        let decoded = reactions_from_tl(&raw);
        assert_eq!(decoded.len(), 3);
        assert_eq!(decoded[0].emoji, "👍");
        assert!(decoded[0].chosen);
        assert_eq!(decoded[1].emoji, tgrs_core::model::Reaction::CUSTOM);
        assert!(decoded[1].chosen);
        assert_eq!(decoded[2].emoji, "⭐");
        assert!(!decoded[2].chosen);

        // Regression: expired `mute_until` must not stay muted forever.
        let expired = tl::types::PeerNotifySettings {
            show_previews: None,
            silent: Some(false),
            mute_until: Some(1_000_000),
            ios_sound: None,
            android_sound: None,
            other_sound: None,
            stories_muted: None,
            stories_hide_sender: None,
            stories_ios_sound: None,
            stories_android_sound: None,
            stories_other_sound: None,
        };
        assert!(!is_muted(&expired));

        // Regression: huge PhotoSize dimensions and i32::MIN photo ids must not overflow/panic.
        let huge_sizes = vec![
            tl::enums::PhotoSize::Size(tl::types::PhotoSize {
                r#type: "a".into(),
                w: 50_000,
                h: 50_000,
                size: 100,
            }),
            tl::enums::PhotoSize::Size(tl::types::PhotoSize {
                r#type: "b".into(),
                w: 60_000,
                h: 60_000,
                size: 200,
            }),
        ];
        let (largest, _, _) = inspect_photo_sizes(&huge_sizes);
        assert_eq!(largest.unwrap().thumb_type, "b");
        let min_photo = tl::types::Photo {
            has_stickers: false,
            id: i64::from(i32::MIN),
            access_hash: 0,
            file_reference: Vec::new(),
            date: 0,
            sizes: huge_sizes,
            video_sizes: None,
            dc_id: 2,
        };
        let media = media_from_photo(&min_photo, 1, 1, None).unwrap();
        assert!(media.file.id >= 1);

        let chosen = chosen_reactions_from_tl(&raw);
        assert_eq!(
            chosen,
            vec![
                ReactionKind::Emoji("👍".into()),
                ReactionKind::CustomEmoji(999)
            ]
        );
        // Removing just "👍" preserves the custom emoji reaction!
        let remaining = merge_chosen_reactions(&chosen, &ReactionKind::Emoji("👍".into()), false);
        assert_eq!(remaining, vec![ReactionKind::CustomEmoji(999)]);

        assert!(
            filter_chat_reactions(vec!["👍".into()], Some(ChatAvailableReactions::None)).is_empty()
        );
        assert_eq!(
            filter_chat_reactions(
                vec!["👍".into(), "🔥".into()],
                Some(ChatAvailableReactions::Some(vec![ReactionKind::Emoji(
                    "🔥".into()
                )]))
            ),
            vec!["🔥".to_owned()]
        );
    }

    #[test]
    fn inline_result_maps_all_12_kinds_and_sticker_doc_extracts_metadata() {
        let cases = [
            ("article", InlineResultKind::Article),
            ("gif", InlineResultKind::Gif),
            ("mpeg4_gif", InlineResultKind::Gif),
            ("photo", InlineResultKind::Photo),
            ("video", InlineResultKind::Video),
            ("sticker", InlineResultKind::Sticker),
            ("file", InlineResultKind::Document),
            ("audio", InlineResultKind::Audio),
            ("voice", InlineResultKind::Voice),
            ("contact", InlineResultKind::Contact),
            ("geo", InlineResultKind::Location),
            ("venue", InlineResultKind::Venue),
            ("game", InlineResultKind::Game),
        ];
        for (raw_ty, expected) in cases {
            let res = inline_bot_result_from_tl(
                tl::types::BotInlineResult {
                    id: "1".into(),
                    r#type: raw_ty.into(),
                    title: Some("t".into()),
                    description: None,
                    url: None,
                    thumb: None,
                    content: None,
                    send_message: tl::types::BotInlineMessageText {
                        no_webpage: false,
                        invert_media: false,
                        message: "hi".into(),
                        entities: None,
                        reply_markup: None,
                    }
                    .into(),
                }
                .into(),
                100,
                None,
            );
            assert_eq!(res.kind, expected, "failed for {raw_ty}");
        }

        let sticker_doc = tl::types::Document {
            id: 777,
            access_hash: 888,
            file_reference: vec![9, 8, 7],
            date: 100,
            mime_type: "image/webp".into(),
            size: 2048,
            thumbs: None,
            video_thumbs: None,
            dc_id: 2,
            attributes: vec![
                tl::types::DocumentAttributeImageSize { w: 512, h: 512 }.into(),
                tl::types::DocumentAttributeSticker {
                    mask: false,
                    alt: "🎉".into(),
                    stickerset: tl::enums::InputStickerSet::Empty,
                    mask_coords: None,
                }
                .into(),
            ],
        };
        let entry = sticker_entry_from_doc(&sticker_doc, None);
        assert_eq!(entry.id, 777);
        assert_eq!(entry.emoji, "🎉");
        assert_eq!((entry.width, entry.height), (512, 512));
        assert!(entry.preview.is_some());
    }

    #[test]
    fn notification_settings_preserve_existing_fields_and_support_reset() {
        let existing = tl::types::PeerNotifySettings {
            show_previews: Some(false),
            silent: Some(true),
            mute_until: Some(i32::MAX),
            ios_sound: None,
            android_sound: None,
            other_sound: None,
            stories_muted: None,
            stories_hide_sender: None,
            stories_ios_sound: None,
            stories_android_sound: None,
            stories_other_sound: None,
        };
        let chat = chat_settings_from_tl(
            42,
            "Alice".into(),
            NotificationScope::PrivateChats,
            &existing,
            Some(false),
            None,
        );
        assert_eq!(chat.alerts, Some(false));
        assert_eq!(chat.preview, Some(false));
        assert_eq!(chat.mentions, Some(false));
        assert_eq!(chat.pinned_messages, None);

        // Changing preview preserves existing mute state; resetting alerts clears mute/silent.
        let keep_mute =
            build_updated_notify_settings(Some(&existing), NotificationOption::Preview, Some(true));
        assert_eq!(keep_mute.show_previews, Some(true));
        assert_eq!(keep_mute.mute_until, Some(i32::MAX));

        let reset_alerts =
            build_updated_notify_settings(Some(&existing), NotificationOption::Alerts, None);
        assert_eq!(reset_alerts.silent, None);
        assert_eq!(reset_alerts.mute_until, None);
        assert_eq!(reset_alerts.show_previews, Some(false));
    }

    #[test]
    fn active_session_maps_device_kind_password_pending_and_blocked_channel_names() {
        assert_eq!(
            classify_session_device_kind("Android", "Pixel 9", "Telegram Android"),
            DeviceKind::Phone
        );
        assert_eq!(
            classify_session_device_kind("Linux", "Chrome 130", "Telegram Web"),
            DeviceKind::Browser
        );
        assert_eq!(
            classify_session_device_kind("Linux", "ThinkPad", "tgrs"),
            DeviceKind::Computer
        );

        let entry = session_entry_from_tl(tl::types::Authorization {
            current: false,
            official_app: true,
            password_pending: true,
            encrypted_requests_disabled: false,
            call_requests_disabled: false,
            unconfirmed: false,
            sim_bind_primary: false,
            hash: 123,
            device_model: "iPhone 16".into(),
            platform: "iOS".into(),
            system_version: "18.1".into(),
            api_id: 1,
            app_name: "Telegram iOS".into(),
            app_version: "11.0".into(),
            date_created: 1_700_000_000,
            date_active: 1_700_000_500,
            ip: "1.2.3.4".into(),
            country: "Germany".into(),
            region: "Berlin".into(),
        });
        assert!(entry.is_password_pending);
        assert_eq!(entry.device_kind, DeviceKind::Phone);
        assert_eq!(entry.location, "Berlin, Germany");
        assert_eq!(entry.device, "iPhone 16 · iOS 18.1");

        let ch: tl::enums::Chat = tl::types::Chat {
            creator: false,
            left: false,
            deactivated: false,
            call_active: false,
            call_not_empty: false,
            noforwards: false,
            id: 55,
            title: "Spam Group".into(),
            photo: tl::enums::ChatPhoto::Empty,
            participants_count: 10,
            date: 0,
            version: 1,
            migrated_to: None,
            admin_rights: None,
            default_banned_rights: None,
        }
        .into();
        let names = blocked_peer_names(&[], &[ch]);
        assert_eq!(names.get(&-55).map(String::as_str), Some("Spam Group"));
    }

    #[test]
    fn file_download_connection_spreads_across_both_download_lanes() {
        assert_eq!(file_download_connection(0), FileConnection::Download(0));
        assert_eq!(file_download_connection(1), FileConnection::Download(1));
        assert_eq!(file_download_connection(2), FileConnection::Download(0));
        assert_eq!(file_download_connection(3), FileConnection::Download(1));
        assert_eq!(file_download_connection(-7), FileConnection::Download(1));
    }

    #[cfg(feature = "cdn")]
    #[test]
    fn parse_cdn_config_keys_groups_valid_pem_and_skips_invalid() {
        const PKCS1_PEM: &str = "\
-----BEGIN RSA PUBLIC KEY-----
MIIBCgKCAQEAzeFcQCp6DkDyKdM6t36hojo6ZKyHWimLcVzINfFlqkK34ZE47CX2
hN51wKu9OLc3MWIbzM/lc1HfJ5t1EkAYbHbrewrouf4RcCmvNwCh6EXTl3ed88Ei
MdanOBMD9sQQ5c5b7L+l+5dgQ8TaY06MYP8zJaBz20AHAKw1dCLUOowea59XpBof
l3y4Jb4wGYs0zItNRAYiVYXkT2/iNfoWMRf4cLOnvH35UH5T66zsmvy9oB6JejNQ
jviNFowoGVbMFzvXCaLXK7iwxMt7ZcX4CiTST6y5w/EJlp3n45/sqbpmmTD4uyDo
QVJlMMN6PSFzfm0cT1ourZ4Hf+6uIH5bqwIDAQAB
-----END RSA PUBLIC KEY-----
";
        const SPKI_PEM: &str = "\
-----BEGIN PUBLIC KEY-----
MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAzeFcQCp6DkDyKdM6t36h
ojo6ZKyHWimLcVzINfFlqkK34ZE47CX2hN51wKu9OLc3MWIbzM/lc1HfJ5t1EkAY
bHbrewrouf4RcCmvNwCh6EXTl3ed88EiMdanOBMD9sQQ5c5b7L+l+5dgQ8TaY06M
YP8zJaBz20AHAKw1dCLUOowea59XpBofl3y4Jb4wGYs0zItNRAYiVYXkT2/iNfoW
MRf4cLOnvH35UH5T66zsmvy9oB6JejNQjviNFowoGVbMFzvXCaLXK7iwxMt7ZcX4
CiTST6y5w/EJlp3n45/sqbpmmTD4uyDoQVJlMMN6PSFzfm0cT1ourZ4Hf+6uIH5b
qwIDAQAB
-----END PUBLIC KEY-----
";

        let cfg = tl::types::CdnConfig {
            public_keys: vec![
                tl::types::CdnPublicKey {
                    dc_id: 203,
                    public_key: PKCS1_PEM.into(),
                }
                .into(),
                tl::types::CdnPublicKey {
                    dc_id: 203,
                    public_key: "not-a-valid-pem".into(),
                }
                .into(),
                tl::types::CdnPublicKey {
                    dc_id: 205,
                    public_key: SPKI_PEM.into(),
                }
                .into(),
            ],
        };
        let keys = parse_cdn_config_keys(cfg);
        assert_eq!(keys.get(&203).map(Vec::len), Some(1));
        assert_eq!(keys.get(&205).map(Vec::len), Some(1));
        assert_eq!(
            keys[&203][0].fingerprint(),
            keys[&205][0].fingerprint(),
            "PKCS#1 and SPKI encodings of the same RSA key must share a fingerprint"
        );
    }
}
