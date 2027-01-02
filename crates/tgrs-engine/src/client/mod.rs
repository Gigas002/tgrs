//! Native Rust Telegram client implementation (`EngineClient`, `EngineRequests`,
//! `EngineFiles`) backing `tgrs-client` when `backend = "grammers"`.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tgrs_core::client::{
    Authenticator, BackendCapabilities, BackendKind, ClientParams, Detour, Login, LoginDetails,
    Notification,
};
#[cfg(feature = "sponsored-messages")]
use tgrs_core::model::SponsoredMessage;
use tgrs_core::model::{
    BlockedSender, ChatSearchFilter, ClientError, Destination, ForwardOptions, InlineQueryResponse,
    MediaCounts, MessageEntry, MessageTopicRef, NotificationOption, NotificationSettings,
    NotificationTarget, PinOptions, PrivacyRules, PrivacySetting, PrivacySettings, ProfileChange,
    ReportStep, SendAs, SessionEntry, SharedMediaFilter, StickerEntry, StickerSetEntry,
    StorageUsage, TdChatList, TdMessageSender, TopicEntry,
};
use tgrs_core::store::Store;
use tokio::sync::mpsc::UnboundedSender;
use tokio::task::JoinHandle;
use zeroize::Zeroizing;

use crate::db::{
    EngineDb, QueuedSend, SCHEMA_VERSION, SCHEMA_VERSION_KEY, SendQueueState, UpdateState,
};
use crate::files::FileManager;
use crate::scheduler::{RequestLane, RequestScheduler, RpcFailureKind, classify_error};
use crate::transport::grammers::GrammersTransport;
use crate::transport::{AuthChallenge, MtprotoTransport};
use crate::updates::{EngineUpdate, UpdateApplier, UpdateOutcome};

#[cfg(test)]
mod tests;

/// Capabilities reported by `tgrs-engine`.
///
/// Secret chats are deliberately omitted (`secret_chats: false`).
pub fn engine_capabilities() -> BackendCapabilities {
    BackendCapabilities {
        backend: BackendKind::Grammers,
        secret_chats: false,
        sponsored_messages: cfg!(feature = "sponsored-messages"),
        tdlib_logging: false,
        qr_login: true,
        email_login: true,
        two_factor: true,
        storage_stats: true,
        proxy_socks5: true,
        proxy_http: true,
        proxy_mtproto: true,
    }
}

struct EngineShared {
    encryption_key: Arc<Mutex<Zeroizing<String>>>,
    store: Arc<Store>,
    db: EngineDb,
    transport: Arc<dyn MtprotoTransport>,
    scheduler: RequestScheduler,
    files: FileManager,
    applier: UpdateApplier,
    notify: Mutex<Option<UnboundedSender<Notification>>>,
    authorized: AtomicBool,
    encrypted: AtomicBool,
    next_local_id: AtomicI64,
}

impl std::fmt::Debug for EngineShared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EngineShared")
            .field("encrypted", &self.encrypted.load(Ordering::Relaxed))
            .field("authorized", &self.authorized.load(Ordering::Relaxed))
            .finish_non_exhaustive()
    }
}

impl EngineShared {
    fn emit(&self, notifications: Vec<Notification>) {
        if let Some(tx) = self.notify.lock().unwrap().as_ref() {
            for n in notifications {
                let _ = tx.send(n);
            }
        }
    }

    /// Carries out what an applied update leaves to do: files to delete, and what to tell the UI.
    async fn settle(&self, outcome: UpdateOutcome) {
        self.files.remove(&outcome.removed_files).await;
        self.emit(outcome.notifications);
    }

    fn encryption_key(&self) -> Zeroizing<String> {
        self.encryption_key.lock().unwrap().clone()
    }
}

/// How long after a message arrived its notification is still news: what was missed while tgrs
/// was closed only counts as unread.
const MAX_ALERT_AGE_SECS: i64 = 5 * 60;
/// How often messages with an auto-delete timer are looked at.
const EXPIRY_INTERVAL: Duration = Duration::from_secs(30);
/// Pauses between attempts to receive updates without a connection.
const FIRST_RECONNECT_PAUSE: Duration = Duration::from_secs(1);
const MAX_RECONNECT_PAUSE: Duration = Duration::from_secs(60);
/// The longest pause while someone waits to sign in.
const MAX_SIGN_IN_PAUSE: Duration = Duration::from_secs(8);
/// How often a pause looks whether they still wait.
const PAUSE_STEP: Duration = Duration::from_millis(250);

impl EngineShared {
    /// Applies Telegram's updates as they come, until the session ends.
    async fn follow_updates(self: &Arc<Self>) {
        let mut pause = FIRST_RECONNECT_PAUSE;
        let mut reconnecting = false;
        // Chats we get updates of and that aren't in any list, as those the user left
        let mut unlisted = HashSet::new();
        loop {
            let transport = self.transport.clone();
            let updates = self
                .scheduler
                .execute("updates.getDifference", RequestLane::Background, || {
                    let t = transport.clone();
                    async move { t.next_updates().await }
                })
                .await;
            match updates {
                Ok(updates) => {
                    pause = FIRST_RECONNECT_PAUSE;
                    if reconnecting {
                        reconnecting = false;
                        self.emit(vec![Notification::ConnectionStateChanged(
                            tgrs_core::client::ConnectionState::Connected,
                        )]);
                    }
                    self.apply_live(updates, &mut unlisted).await;
                    if let Err(err) = self.transport.confirm_updates().await {
                        tracing::warn!(message = %err.message, "couldn't save the updates' state");
                    }
                }
                Err(err) if classify_error(&err) == RpcFailureKind::AuthKeyInvalid => {
                    tracing::warn!(message = %err.message, "signed out, no more updates");
                    return;
                }
                Err(err) => {
                    if !reconnecting {
                        reconnecting = true;
                        self.emit(vec![Notification::ConnectionStateChanged(
                            tgrs_core::client::ConnectionState::Connecting,
                        )]);
                    }
                    tracing::debug!(message = %err.message, ?pause, "no updates, trying again");
                    self.scheduler.pause(pause).await;
                    pause = (pause * 2).min(MAX_RECONNECT_PAUSE);
                }
            }
        }
    }

    async fn apply_live(self: &Arc<Self>, updates: Vec<EngineUpdate>, unlisted: &mut HashSet<i64>) {
        self.load_new_chats(&updates, unlisted).await;
        let news_since = unix_now() - MAX_ALERT_AGE_SECS;
        for update in updates {
            let is_news = match &update {
                EngineUpdate::NewMessage { message, .. } => {
                    i64::from(message.timestamp()) >= news_since
                }
                _ => true,
            };
            match self.applier.apply(update).await {
                Ok(mut outcome) => {
                    if !is_news {
                        outcome
                            .notifications
                            .retain(|n| !matches!(n, Notification::NewMessage(_)));
                    }
                    self.settle(outcome).await;
                }
                Err(err) => tracing::error!(%err, "couldn't store an update"),
            }
        }
    }

    /// Loads the chat list again for the first message of a chat that isn't in it.
    async fn load_new_chats(
        self: &Arc<Self>,
        updates: &[EngineUpdate],
        unlisted: &mut HashSet<i64>,
    ) {
        let unknown = |unlisted: &HashSet<i64>| -> Vec<i64> {
            let chats = self.store.chats();
            updates
                .iter()
                .filter_map(|update| match update {
                    EngineUpdate::NewMessage { chat_id, .. } => Some(*chat_id),
                    _ => None,
                })
                .filter(|id| !chats.contains_key(id) && !unlisted.contains(id))
                .collect()
        };
        let requests = Requests {
            shared: self.clone(),
        };
        for list in [TdChatList::Main, TdChatList::Archive] {
            if unknown(unlisted).is_empty() {
                return;
            }
            requests.load_chats(list, 100).await;
        }
        let left = unknown(unlisted);
        unlisted.extend(left);
    }

    /// Deletes messages when their auto-delete timer runs out, with or without a connection.
    async fn follow_timers(&self) {
        let mut interval = tokio::time::interval(EXPIRY_INTERVAL);
        loop {
            interval.tick().await;
            match self.applier.forget_expired(unix_now()).await {
                Ok(outcome) => self.settle(outcome).await,
                Err(err) => tracing::error!(%err, "couldn't delete expired messages"),
            }
        }
    }
}

/// A task that ends with its owner.
#[derive(Debug)]
struct Background(JoinHandle<()>);

impl Drop for Background {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Native Rust Telegram backend client (`tgrs-engine`).
#[derive(Debug)]
pub struct Client {
    shared: Arc<EngineShared>,
    background: Option<Background>,
}

impl Client {
    /// Opens a new `tgrs-engine` client using `params.database_dir/engine.db`
    /// (never touches TDLib's database files).
    pub fn open(store: Arc<Store>, params: ClientParams) -> Result<Self, ClientError> {
        let db = if params.use_message_database || params.use_chat_info_database {
            #[cfg(feature = "sqlite")]
            {
                EngineDb::open_sqlite(params.database_dir.join(crate::db::ENGINE_DB_FILENAME))?
            }
            #[cfg(all(not(feature = "sqlite"), feature = "turso"))]
            {
                let path = params.database_dir.join(crate::db::ENGINE_DB_FILENAME);
                match tokio::runtime::Handle::try_current() {
                    Ok(handle)
                        if handle.runtime_flavor()
                            == tokio::runtime::RuntimeFlavor::MultiThread =>
                    {
                        tokio::task::block_in_place(|| {
                            handle.block_on(EngineDb::open_turso(&path))
                        })?
                    }
                    _ => {
                        let rt = tokio::runtime::Builder::new_current_thread()
                            .enable_all()
                            .build()
                            .map_err(|e| {
                                ClientError::new(500, format!("failed to build tokio runtime: {e}"))
                            })?;
                        rt.block_on(EngineDb::open_turso(&path))?
                    }
                }
            }
            #[cfg(all(not(feature = "sqlite"), not(feature = "turso")))]
            {
                EngineDb::memory()
            }
        } else {
            EngineDb::memory()
        };
        let shared_key = Arc::new(Mutex::new(Zeroizing::new(
            params.database_encryption_key.clone(),
        )));
        let transport = Arc::new(GrammersTransport::with_shared_key(
            params.clone(),
            db.clone(),
            Arc::clone(&shared_key),
        ));
        Ok(Self::with_components_and_key(
            store,
            params,
            db,
            transport,
            RequestScheduler::new(),
            shared_key,
        ))
    }

    /// Constructs a client with explicit storage, transport, and scheduler
    /// (used for tests and for plugging in the `grammers` MTProto driver).
    pub fn with_components(
        store: Arc<Store>,
        params: ClientParams,
        db: EngineDb,
        transport: Arc<dyn MtprotoTransport>,
        scheduler: RequestScheduler,
    ) -> Self {
        let shared_key = Arc::new(Mutex::new(Zeroizing::new(
            params.database_encryption_key.clone(),
        )));
        Self::with_components_and_key(store, params, db, transport, scheduler, shared_key)
    }

    fn with_components_and_key(
        store: Arc<Store>,
        params: ClientParams,
        db: EngineDb,
        transport: Arc<dyn MtprotoTransport>,
        scheduler: RequestScheduler,
        encryption_key: Arc<Mutex<Zeroizing<String>>>,
    ) -> Self {
        let encrypted = !params.database_encryption_key.is_empty();
        db.set_encryption_key(&params.database_encryption_key);
        let files = FileManager::new(
            params.database_dir.clone(),
            store.clone(),
            db.clone(),
            transport.clone(),
            scheduler.clone(),
        );
        let applier = UpdateApplier::new(store.clone(), db.clone(), UpdateState::default());
        let shared = Arc::new(EngineShared {
            encryption_key,
            store,
            db,
            transport,
            scheduler,
            files,
            applier,
            notify: Mutex::new(None),
            authorized: AtomicBool::new(false),
            encrypted: AtomicBool::new(encrypted),
            next_local_id: AtomicI64::new(-1),
        });
        Self {
            shared,
            background: None,
        }
    }

    /// Follows Telegram's updates and the auto-delete timers from now on.
    fn start_background(&mut self) {
        let shared = self.shared.clone();
        self.background = Some(Background(tokio::spawn(async move {
            tokio::join!(shared.follow_updates(), shared.follow_timers());
        })));
    }

    async fn stop_background(&mut self) {
        if let Some(mut background) = self.background.take() {
            background.0.abort();
            let _ = (&mut background.0).await;
        }
    }

    /// Capabilities of `tgrs-engine`.
    pub fn capabilities(&self) -> BackendCapabilities {
        engine_capabilities()
    }

    /// Returns a cheaply cloneable [`Requests`] handle.
    pub fn requests(&self) -> Requests {
        Requests {
            shared: self.shared.clone(),
        }
    }

    /// Returns a reference to the underlying [`EngineDb`].
    pub fn db(&self) -> &EngineDb {
        &self.shared.db
    }

    /// Returns a reference to the [`UpdateApplier`].
    pub fn applier(&self) -> &UpdateApplier {
        &self.shared.applier
    }

    /// Whether the client has completed authorization.
    pub fn is_authorized(&self) -> bool {
        self.shared.authorized.load(Ordering::Acquire)
    }

    /// Whether local auth keys are encrypted with the keychain key.
    pub fn is_database_encrypted(&self) -> bool {
        self.shared.encrypted.load(Ordering::Acquire)
    }

    /// Registers the UI notification channel.
    pub fn start(&mut self, notify: UnboundedSender<Notification>) {
        self.shared.files.set_notifier(Some(notify.clone()));
        *self.shared.notify.lock().unwrap() = Some(notify);
    }

    /// Hydrates [`Store`] from persisted local `engine.db` (chats, users, `me`, update state)
    /// so chats and cached messages are immediately readable even while offline.
    pub async fn hydrate_from_db(&self) -> Result<(), ClientError> {
        self.drop_old_cache().await?;
        let me = self.shared.db.load_me_id().await?;
        if me != 0 {
            self.shared.store.set_me(me);
        }
        let state = self.shared.db.load_update_state().await?;
        self.shared.applier.set_state(state).await?;
        for user in self.shared.db.load_users().await? {
            self.shared.store.users().insert(user.id, user);
        }
        for chat in self.shared.db.load_chats().await? {
            self.shared.store.upsert_chat(chat);
        }
        let files = self.shared.db.load_all_files().await?.into_iter();
        let files = files.filter(|file| file.completed).map(|file| file.file_id);
        self.shared.store.set_files(files, true);
        if self.shared.db.has_encrypted_auth_keys().await? {
            self.shared.encrypted.store(true, Ordering::Release);
        }
        // Ensure new local send-queue ids never collide with persisted pending/failed sends.
        if let Ok(queued) = self.shared.db.load_send_queue().await
            && let Some(min_id) = queued.iter().map(|q| q.local_id).min()
        {
            let next = min_id.min(0).saturating_sub(1);
            self.shared.next_local_id.fetch_min(next, Ordering::Relaxed);
        }
        let expired = self.shared.applier.forget_expired(unix_now()).await?;
        self.shared.settle(expired).await;
        self.shared.emit(vec![Notification::ChatListChanged]);
        Ok(())
    }

    /// Upgrades older `engine.db` schemas in place:
    /// - v1 -> v2: clears messages & cached files from versions up to 0.4.0 (self-destruct/delete fix).
    /// - v2 -> v3: AEAD-seals existing plaintext chat/user/topic/message/send-queue rows when an
    ///   encryption key is configured.
    async fn drop_old_cache(&self) -> Result<(), ClientError> {
        let db = &self.shared.db;
        let current = db
            .get_meta(SCHEMA_VERSION_KEY)
            .await?
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(SCHEMA_VERSION);
        if current >= SCHEMA_VERSION {
            return Ok(());
        }
        if current == 1 {
            self.shared.files.clear_cache(None).await?;
            db.clear_messages().await?;
        }
        let enc_key = self.shared.encryption_key();
        if !enc_key.is_empty() {
            db.rotate_record_encryption("", &enc_key).await?;
        }
        db.set_meta(SCHEMA_VERSION_KEY, &SCHEMA_VERSION.to_string())
            .await?;
        Ok(())
    }

    /// Runs interactive authorization (existing auth key resume, phone+code,
    /// email verification, 2FA password, QR code, and new-account registration).
    pub async fn authorize(&mut self, auth: &mut impl Authenticator) {
        let _ = self.hydrate_from_db().await;
        let enc_key = self.shared.encryption_key();
        let home_dc = match self.shared.db.load_home_dc_id().await {
            Ok(Some(dc)) => dc,
            Ok(None) => {
                // Backward compatibility for sessions created before `home_dc_id` was persisted:
                // prefer any stored non-default DC (e.g. DC 1/3/4/5 after migration), else DC 2.
                let stored = self.shared.db.list_auth_key_dcs().await.unwrap_or_default();
                stored
                    .iter()
                    .copied()
                    .find(|&dc| dc != 2)
                    .or_else(|| stored.first().copied())
                    .unwrap_or(2)
            }
            Err(err) => {
                auth.report_error(&err.to_string());
                return;
            }
        };
        let existing_key = match self.shared.db.load_auth_key(home_dc, &enc_key).await {
            Ok(key) => key,
            Err(err) => {
                auth.report_error(&err.to_string());
                return;
            }
        };

        let key = existing_key.as_deref().map(Vec::as_slice);
        if key.is_none() {
            auth.sign_in_needed(self.login_details(None));
        }
        let Some(mut challenge) = self.first_challenge(home_dc, key, auth).await else {
            return;
        };

        const MAX_INTERACTIVE_STEPS: usize = 32;
        const MAX_QR_POLLS: usize = 150;
        let mut interactive_steps = 0usize;
        let mut qr_polls = 0usize;
        let mut last_qr_link: Option<String> = None;
        let mut country = None;
        loop {
            let is_qr_poll = matches!(challenge, AuthChallenge::WaitQrConfirmation { .. });
            if is_qr_poll {
                qr_polls += 1;
                if qr_polls > MAX_QR_POLLS {
                    auth.report_error("QR login timed out; please try again");
                    challenge = AuthChallenge::NeedLogin;
                    continue;
                }
            } else {
                qr_polls = 0;
                last_qr_link = None;
                interactive_steps += 1;
                if interactive_steps > MAX_INTERACTIVE_STEPS {
                    break;
                }
                auth.told(self.login_details(country.clone()));
            }
            match challenge {
                AuthChallenge::Authorized {
                    user,
                    dc_id,
                    auth_key,
                } => {
                    let now = unix_now();
                    if let Err(err) = self
                        .shared
                        .db
                        .save_auth_key(dc_id, &enc_key, &auth_key, now)
                        .await
                    {
                        auth.report_error(&err.to_string());
                        return;
                    }
                    let _ = self.shared.db.save_home_dc_id(dc_id).await;
                    let _ = self.shared.db.save_me_id(user.id).await;
                    let _ = self.shared.db.upsert_user(&user, now).await;
                    self.shared.store.set_me(user.id);
                    self.shared.store.users().insert(user.id, user);
                    self.shared
                        .encrypted
                        .store(!enc_key.is_empty(), Ordering::Release);
                    self.shared.authorized.store(true, Ordering::Release);
                    self.start_background();
                    return;
                }
                AuthChallenge::NeedLogin => {
                    if !auth.can_answer() {
                        return;
                    }
                    let login = auth.login();
                    if matches!(&login, Login::PhoneNumber(phone) if phone.trim().is_empty()) {
                        return;
                    }
                    challenge = self.turn(Detour::Login(login), auth, challenge).await;
                }
                AuthChallenge::NeedCode => {
                    if !auth.can_answer() {
                        return;
                    }
                    let code = auth.code();
                    if let Some(detour) = auth.detour() {
                        challenge = self.turn(detour, auth, challenge).await;
                        continue;
                    }
                    if code.trim().is_empty() {
                        return;
                    }
                    match self.shared.transport.submit_login_code(&code).await {
                        Ok(next) => challenge = next,
                        Err(err) => {
                            tracing::warn!(
                                code = err.code,
                                message = %err.message,
                                "verification code rejected"
                            );
                            auth.report_error(&err.message);
                        }
                    }
                }
                AuthChallenge::NeedEmailAddress => {
                    if !auth.can_answer() {
                        return;
                    }
                    let email = auth.email_address();
                    if let Some(detour) = auth.detour() {
                        challenge = self.turn(detour, auth, challenge).await;
                        continue;
                    }
                    if email.trim().is_empty() {
                        return;
                    }
                    match self.shared.transport.submit_email_address(&email).await {
                        Ok(next) => challenge = next,
                        Err(err) => auth.report_error(&err.message),
                    }
                }
                AuthChallenge::NeedEmailCode => {
                    if !auth.can_answer() {
                        return;
                    }
                    let code = auth.email_code();
                    if let Some(detour) = auth.detour() {
                        challenge = self.turn(detour, auth, challenge).await;
                        continue;
                    }
                    if code.trim().is_empty() {
                        return;
                    }
                    match self.shared.transport.submit_email_code(&code).await {
                        Ok(next) => challenge = next,
                        Err(err) => auth.report_error(&err.message),
                    }
                }
                AuthChallenge::NeedPassword => {
                    if !auth.can_answer() {
                        return;
                    }
                    let password = auth.password();
                    if let Some(detour) = auth.detour() {
                        challenge = self.turn(detour, auth, challenge).await;
                        continue;
                    }
                    if password.is_empty() {
                        return;
                    }
                    match self.shared.transport.submit_password(&password).await {
                        Ok(next) => challenge = next,
                        Err(err) => auth.report_error(&err.message),
                    }
                }
                AuthChallenge::NeedRegistration => {
                    if !auth.can_answer() {
                        return;
                    }
                    let (first, last) = auth.registration();
                    if let Some(detour) = auth.detour() {
                        challenge = self.turn(detour, auth, challenge).await;
                        continue;
                    }
                    if first.trim().is_empty() {
                        return;
                    }
                    match self
                        .shared
                        .transport
                        .submit_registration(&first, &last)
                        .await
                    {
                        Ok(next) => challenge = next,
                        Err(err) => auth.report_error(&err.message),
                    }
                }
                AuthChallenge::WaitQrConfirmation { link } => {
                    if let Some(detour) = auth.detour() {
                        let stay = AuthChallenge::WaitQrConfirmation { link };
                        challenge = self.turn(detour, auth, stay).await;
                        continue;
                    }
                    if !auth.can_answer() {
                        return;
                    }
                    if last_qr_link.as_deref() != Some(link.as_str()) {
                        auth.confirm_link(&link);
                        last_qr_link = Some(link);
                    }
                    if country.is_none() {
                        country = self.shared.transport.login_country().await;
                        auth.told(self.login_details(country.clone()));
                        // Asked once, whether it is known or not
                        country.get_or_insert_default();
                    }
                    challenge = match self.shared.transport.poll_qr_login().await {
                        Ok(next) => next,
                        Err(err) => {
                            auth.report_error(&err.message);
                            AuthChallenge::NeedLogin
                        }
                    }
                }
            }
        }
        auth.report_error("authorization exceeded maximum step limit");
    }

    /// What Telegram asks first, once it can be reached; `None` if `auth` doesn't wait for that.
    async fn first_challenge(
        &self,
        home_dc: i32,
        key: Option<&[u8]>,
        auth: &mut impl Authenticator,
    ) -> Option<AuthChallenge> {
        let mut pause = FIRST_RECONNECT_PAUSE;
        loop {
            let err = match self.shared.transport.auth_state(home_dc, key).await {
                Ok(challenge) => return Some(challenge),
                Err(err) => err,
            };
            if classify_error(&err) != RpcFailureKind::Transient {
                auth.report_error(&err.message);
                return None;
            }
            tracing::debug!(message = %err.message, ?pause, "can't reach Telegram");
            if !auth.unreachable(&err.message) {
                return None;
            }
            let mut left = pause;
            while !left.is_zero() {
                if !auth.can_answer() {
                    return None;
                }
                let step = left.min(PAUSE_STEP);
                self.shared.scheduler.pause(step).await;
                left -= step;
            }
            pause = (pause * 2).min(MAX_SIGN_IN_PAUSE);
        }
    }

    /// What the screens that sign in may know.
    fn login_details(&self, country: Option<String>) -> LoginDetails {
        LoginDetails {
            country: country.filter(|country| !country.is_empty()),
            leaves_qr: true,
            ..self.shared.transport.login_details()
        }
    }

    /// The step after `detour`; `stay` if Telegram refuses it.
    async fn turn(
        &self,
        detour: Detour,
        auth: &mut impl Authenticator,
        stay: AuthChallenge,
    ) -> AuthChallenge {
        let transport = &self.shared.transport;
        let next = match detour {
            Detour::Login(Login::PhoneNumber(phone)) => transport.request_login_code(&phone).await,
            Detour::Login(Login::QrCode) => transport.request_qr_login().await,
            Detour::ResendCode => transport.resend_login_code().await,
        };
        next.unwrap_or_else(|err| {
            auth.report_error(&err.message);
            stay
        })
    }

    /// Re-encrypts all persisted MTProto auth keys and cached `engine.db` records under `key`.
    pub async fn set_database_encryption_key(&mut self, key: String) -> Result<(), ClientError> {
        let new_key = Zeroizing::new(key);
        let old_key = self.shared.encryption_key();
        let now = unix_now();
        self.shared
            .db
            .rotate_auth_keys(&old_key, &new_key, now)
            .await?;
        if let Err(err) = self
            .shared
            .db
            .rotate_record_encryption(&old_key, &new_key)
            .await
        {
            // Roll back auth-key rotation so auth keys and record encryption stay in sync.
            let _ = self
                .shared
                .db
                .rotate_auth_keys(&new_key, &old_key, now)
                .await;
            return Err(err.into());
        }
        self.shared.db.set_encryption_key(&new_key);
        let is_encrypted = !new_key.is_empty();
        *self.shared.encryption_key.lock().unwrap() = new_key;
        self.shared.encrypted.store(is_encrypted, Ordering::Release);
        Ok(())
    }

    /// Synchronizes missed updates via `updates.getDifference` and applies them.
    pub async fn sync_difference(&self) -> Result<usize, ClientError> {
        let state = self.shared.applier.state();
        let transport = self.shared.transport.clone();
        let (next_state, updates) = self
            .shared
            .scheduler
            .execute("updates.getDifference", RequestLane::Background, || {
                let t = transport.clone();
                async move { t.get_difference(state).await }
            })
            .await?;
        let count = updates.len();
        for update in updates {
            let outcome = self.shared.applier.apply(update).await?;
            self.shared.settle(outcome).await;
        }
        self.shared.applier.set_state(next_state).await?;
        Ok(count)
    }

    /// Applies one incoming [`EngineUpdate`], triggering `sync_difference` when a
    /// `pts` gap is detected.
    pub async fn apply_update(&self, update: EngineUpdate) -> Result<(), ClientError> {
        let outcome = self.shared.applier.apply(update).await?;
        let gap_detected = outcome.gap_detected;
        self.shared.settle(outcome).await;
        if gap_detected {
            let _ = self.sync_difference().await;
        }
        Ok(())
    }

    /// Fetches the current user into [`Store`] and `engine.db`.
    pub async fn get_me(&self) {
        let transport = self.shared.transport.clone();
        if let Ok(user) = self
            .shared
            .scheduler
            .execute("users.getSelf", RequestLane::Interactive, || {
                let t = transport.clone();
                async move { t.get_me().await }
            })
            .await
        {
            let _ = self.shared.db.save_me_id(user.id).await;
            let _ = self.shared.db.upsert_user(&user, unix_now()).await;
            self.shared.store.set_me(user.id);
            self.shared.store.users().insert(user.id, user);
        }
    }

    /// Closes the client while preserving persisted session & message DB state.
    pub async fn close(&mut self) {
        self.stop_background().await;
        self.requests().offline().await;
        *self.shared.notify.lock().unwrap() = None;
        self.shared.files.set_notifier(None);
    }

    /// Waits for background work to complete after [`Self::close`].
    pub async fn join(&mut self) {}

    /// Signs out on Telegram and destroys all locally persisted auth keys, cached data,
    /// downloaded files, and in-memory store state.
    pub async fn log_out(&mut self) {
        self.stop_background().await;
        let _ = self.shared.transport.log_out().await;
        let _ = self.shared.files.clear_cache(None).await;
        let _ = self.shared.db.wipe_all().await;
        self.shared.store.clear();
        self.shared.authorized.store(false, Ordering::Release);
    }

    /// Loads up to `limit` more chats of `chat_list`.
    pub async fn load_chats(&self, chat_list: TdChatList, limit: i32) -> bool {
        self.requests().load_chats(chat_list, limit).await
    }
}

/// Cheaply cloneable request handle for `tgrs-engine`.
#[derive(Debug, Clone)]
pub struct Requests {
    shared: Arc<EngineShared>,
}

impl Requests {
    /// Capabilities of `tgrs-engine`.
    pub fn capabilities(&self) -> BackendCapabilities {
        engine_capabilities()
    }

    /// Returns a file-transfer handle.
    pub fn files(&self) -> Files {
        Files {
            manager: self.shared.files.clone(),
        }
    }

    /// Loads up to `limit` chats for `chat_list` from transport (falling back to DB when offline).
    pub async fn load_chats(&self, chat_list: TdChatList, limit: i32) -> bool {
        let transport = self.shared.transport.clone();
        match self
            .shared
            .scheduler
            .execute("messages.getDialogs", RequestLane::Interactive, || {
                let t = transport.clone();
                async move { t.get_dialogs(chat_list, limit).await }
            })
            .await
        {
            Ok((chats, users)) => {
                let has_more = !chats.is_empty();
                let now = unix_now();
                for user in users {
                    let _ = self.shared.db.upsert_user(&user, now).await;
                    self.shared.store.users().insert(user.id, user);
                }
                for chat in chats {
                    let _ = self.shared.db.upsert_chat(&chat, now).await;
                    self.shared.store.upsert_chat(chat);
                }
                let (basic_groups, supergroups) = self.shared.transport.drain_discovered_groups();
                for bg in basic_groups {
                    self.shared.store.basic_groups().insert(bg.id, bg);
                }
                for sg in supergroups {
                    self.shared.store.supergroups().insert(sg.id, sg);
                }
                self.shared.emit(vec![Notification::ChatListChanged]);
                has_more
            }
            Err(_) => {
                if let Ok(chats) = self.shared.db.load_chats().await {
                    for chat in chats {
                        self.shared.store.upsert_chat(chat);
                    }
                    self.shared.emit(vec![Notification::ChatListChanged]);
                }
                false
            }
        }
    }

    /// Marks the open chat's unread messages as read.
    pub async fn view_all_messages(&self) {
        let chat_id = self.shared.store.open_chat_id_i64();
        if chat_id == 0 {
            return;
        }
        let Some(max_id) = self.shared.store.newest_message_id() else {
            return;
        };
        let transport = self.shared.transport.clone();
        if self
            .shared
            .scheduler
            .execute("messages.readHistory", RequestLane::Interactive, || {
                let t = transport.clone();
                async move { t.mark_read(chat_id, max_id).await }
            })
            .await
            .is_ok()
        {
            let _ = self
                .shared
                .applier
                .apply(EngineUpdate::ChatReadInbox {
                    chat_id,
                    last_read_inbox_message_id: max_id,
                    unread_count: 0,
                })
                .await
                .map(|o| self.shared.emit(o.notifications));
        }
    }

    /// Mutes or unmutes a chat.
    pub async fn set_chat_muted(&self, chat_id: i64, muted: bool) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute(
                "account.updateNotifySettings",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    async move { t.set_chat_muted(chat_id, muted).await }
                },
            )
            .await?;
        let outcome = self
            .shared
            .applier
            .apply(EngineUpdate::ChatMuted {
                chat_id,
                is_muted: muted,
            })
            .await?;
        self.shared.emit(outcome.notifications);
        Ok(())
    }

    /// Fetches notification settings for all scopes and optionally `chat_id`.
    pub async fn notification_settings(
        &self,
        chat_id: Option<i64>,
    ) -> Result<NotificationSettings, ClientError> {
        let transport = self.shared.transport.clone();
        let mut settings = self
            .shared
            .scheduler
            .execute(
                "account.getNotifySettings",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    async move { t.notification_settings(chat_id).await }
                },
            )
            .await?;
        if let Some(chat) = settings.chat.as_mut()
            && chat.title.is_empty()
            && let Some(title) = self.shared.store.name_from_chats(chat.chat_id)
        {
            chat.title = title;
        }
        Ok(settings)
    }

    /// Updates a scope or chat notification option.
    pub async fn set_notification_option(
        &self,
        target: NotificationTarget,
        option: NotificationOption,
        value: Option<bool>,
    ) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute(
                "account.updateNotifySettings",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    async move { t.set_notification_option(target, option, value).await }
                },
            )
            .await
    }

    /// Fetches server-side privacy settings.
    pub async fn privacy_settings(&self) -> Result<PrivacySettings, ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("account.getPrivacy", RequestLane::Interactive, || {
                let t = transport.clone();
                async move { t.privacy_settings().await }
            })
            .await
    }

    /// Updates one server-side privacy setting.
    pub async fn set_privacy_rules(
        &self,
        setting: PrivacySetting,
        rules: &PrivacyRules,
    ) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        let rules = rules.clone();
        self.shared
            .scheduler
            .execute("account.setPrivacy", RequestLane::Interactive, || {
                let t = transport.clone();
                let r = rules.clone();
                async move { t.set_privacy_rules(setting, r).await }
            })
            .await
    }

    /// Updates read-date privacy visibility.
    pub async fn set_show_read_date(&self, show: bool) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute(
                "account.setGlobalPrivacySettings",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    async move { t.set_show_read_date(show).await }
                },
            )
            .await
    }

    /// Sends a typing indicator to `chat_id` (always sent per Telegram API terms §1.4).
    pub async fn send_typing(&self, chat_id: i64, topic: Option<MessageTopicRef>) {
        let transport = self.shared.transport.clone();
        let _ = self
            .shared
            .scheduler
            .execute("messages.setTyping", RequestLane::Background, || {
                let t = transport.clone();
                async move { t.send_typing(chat_id, topic).await }
            })
            .await;
    }

    /// Moves a chat to or from the Archive list.
    pub async fn set_chat_archived(&self, chat_id: i64, archived: bool) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("folders.editPeerFolders", RequestLane::Interactive, || {
                let t = transport.clone();
                async move { t.set_chat_archived(chat_id, archived).await }
            })
            .await?;
        let positions = self
            .shared
            .store
            .chats()
            .get(&chat_id)
            .map(|c| {
                let target = if archived {
                    TdChatList::Archive
                } else {
                    TdChatList::Main
                };
                c.positions
                    .iter()
                    .map(|p| tgrs_core::model::ChatPosition {
                        list: target,
                        order: p.order.max(1),
                        is_pinned: p.is_pinned,
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        if !positions.is_empty() {
            let outcome = self
                .shared
                .applier
                .apply(EngineUpdate::ChatPositions { chat_id, positions })
                .await?;
            self.shared.emit(outcome.notifications);
        }
        Ok(())
    }

    /// Pins or unpins a chat in its list.
    pub async fn set_chat_pinned(&self, chat_id: i64, pinned: bool) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("messages.toggleDialogPin", RequestLane::Interactive, || {
                let t = transport.clone();
                async move { t.set_chat_pinned(chat_id, pinned).await }
            })
            .await?;
        let positions = self
            .shared
            .store
            .chats()
            .get(&chat_id)
            .map(|c| {
                c.positions
                    .iter()
                    .map(|p| tgrs_core::model::ChatPosition {
                        list: p.list,
                        order: p.order.max(1),
                        is_pinned: pinned,
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        if !positions.is_empty() {
            let outcome = self
                .shared
                .applier
                .apply(EngineUpdate::ChatPositions { chat_id, positions })
                .await?;
            self.shared.emit(outcome.notifications);
        }
        Ok(())
    }

    /// Saves or clears a chat or forum-topic draft.
    pub async fn set_draft(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        text: &str,
    ) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        let draft_text = text.to_owned();
        self.shared
            .scheduler
            .execute("messages.saveDraft", RequestLane::Interactive, || {
                let t = transport.clone();
                let body = draft_text.clone();
                async move { t.set_draft(chat_id, topic_id, body).await }
            })
            .await?;
        let outcome = self
            .shared
            .applier
            .apply(EngineUpdate::ChatDraft {
                chat_id,
                topic_id,
                draft: text.to_owned(),
            })
            .await?;
        self.shared.emit(outcome.notifications);
        Ok(())
    }

    /// Reorders pinned chats.
    pub async fn set_pinned_chats(
        &self,
        archived: bool,
        chat_ids: Vec<i64>,
    ) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute(
                "messages.reorderPinnedDialogs",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    let ids = chat_ids.clone();
                    async move { t.set_pinned_chats(archived, ids).await }
                },
            )
            .await
    }

    /// Marks a chat read or unread.
    pub async fn set_chat_read(
        &self,
        chat_id: i64,
        read: bool,
        last_message_id: i64,
    ) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        if read {
            self.shared
                .scheduler
                .execute("messages.readHistory", RequestLane::Interactive, || {
                    let t = transport.clone();
                    async move { t.mark_read(chat_id, last_message_id).await }
                })
                .await?;
            let outcome = self
                .shared
                .applier
                .apply(EngineUpdate::ChatReadInbox {
                    chat_id,
                    last_read_inbox_message_id: last_message_id,
                    unread_count: 0,
                })
                .await?;
            self.shared.emit(outcome.notifications);
        } else {
            self.shared
                .scheduler
                .execute(
                    "messages.markDialogUnread",
                    RequestLane::Interactive,
                    || {
                        let t = transport.clone();
                        async move { t.set_chat_unread_mark(chat_id, true).await }
                    },
                )
                .await?;
            let outcome = self
                .shared
                .applier
                .apply(EngineUpdate::ChatMarkedAsUnread {
                    chat_id,
                    is_marked_as_unread: true,
                })
                .await?;
            self.shared.emit(outcome.notifications);
        }
        Ok(())
    }

    /// Leaves a group or channel.
    pub async fn leave_chat(&self, chat_id: i64) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("channels.leaveChannel", RequestLane::Interactive, || {
                let t = transport.clone();
                async move { t.leave_chat(chat_id).await }
            })
            .await?;
        self.shared.db.delete_chat(chat_id).await?;
        let mut chats = self.shared.store.chats();
        if let Some(chat) = chats.get_mut(&chat_id) {
            self.shared.store.set_chat_positions(chat, Vec::new());
        }
        chats.remove(&chat_id);
        drop(chats);
        self.shared.emit(vec![Notification::ChatListChanged]);
        Ok(())
    }

    /// Deletes a chat.
    pub async fn delete_chat(&self, chat_id: i64) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("messages.deleteHistory", RequestLane::Interactive, || {
                let t = transport.clone();
                async move { t.delete_chat(chat_id).await }
            })
            .await?;
        self.shared.db.delete_chat(chat_id).await?;
        let mut chats = self.shared.store.chats();
        if let Some(chat) = chats.get_mut(&chat_id) {
            self.shared.store.set_chat_positions(chat, Vec::new());
        }
        chats.remove(&chat_id);
        drop(chats);
        self.shared.emit(vec![Notification::ChatListChanged]);
        Ok(())
    }

    /// Clears a chat's history.
    pub async fn clear_chat_history(
        &self,
        chat_id: i64,
        for_everyone: bool,
    ) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("messages.deleteHistory", RequestLane::Interactive, || {
                let t = transport.clone();
                async move { t.clear_chat_history(chat_id, for_everyone).await }
            })
            .await?;
        self.shared.db.clear_chat_messages(chat_id).await?;
        if self.shared.store.open_chat_id_i64() == chat_id {
            self.shared.store.clear_open_chat_messages();
        }
        Ok(())
    }

    /// Resolves a public `@username` to a chat id and caches the chat.
    pub async fn search_public_chat(&self, username: &str) -> Result<i64, ClientError> {
        let transport = self.shared.transport.clone();
        let name = username.to_owned();
        let chat = self
            .shared
            .scheduler
            .execute("contacts.resolveUsername", RequestLane::Interactive, || {
                let t = transport.clone();
                let u = name.clone();
                async move { t.search_public_chat(&u).await }
            })
            .await?;
        let id = chat.id;
        self.shared.db.upsert_chat(&chat, unix_now()).await?;
        self.shared.store.upsert_chat(chat);
        Ok(id)
    }

    /// Blocks or unblocks a sender.
    pub async fn set_sender_blocked(
        &self,
        sender: TdMessageSender,
        blocked: bool,
    ) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("contacts.block", RequestLane::Interactive, || {
                let t = transport.clone();
                async move { t.set_sender_blocked(sender, blocked).await }
            })
            .await
    }

    /// Blocks or unblocks the peer of a private chat.
    pub async fn set_chat_blocked(&self, chat_id: i64, blocked: bool) -> Result<(), ClientError> {
        self.set_sender_blocked(TdMessageSender::User(chat_id), blocked)
            .await?;
        if let Some(chat) = self.shared.store.chats().get_mut(&chat_id) {
            chat.is_blocked = blocked;
        }
        Ok(())
    }

    /// Lists blocked senders.
    pub async fn blocked_senders(&self) -> Result<Vec<BlockedSender>, ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("contacts.getBlocked", RequestLane::Interactive, || {
                let t = transport.clone();
                async move { t.blocked_senders().await }
            })
            .await
    }

    /// Advances a report flow on a chat/messages.
    pub async fn report_chat(
        &self,
        chat_id: i64,
        option_id: &str,
        message_ids: Vec<i64>,
        text: &str,
    ) -> Result<ReportStep, ClientError> {
        let transport = self.shared.transport.clone();
        let opt = option_id.to_owned();
        let body = text.to_owned();
        self.shared
            .scheduler
            .execute("messages.report", RequestLane::Interactive, || {
                let t = transport.clone();
                let o = opt.clone();
                let ids = message_ids.clone();
                let b = body.clone();
                async move { t.report_chat(chat_id, &o, ids, &b).await }
            })
            .await
    }

    /// Forwards messages to another chat, enforcing Telegram's `can_be_forwarded`
    /// content protection flag (Telegram API terms §3.1).
    pub async fn forward_messages(
        &self,
        chat_id: i64,
        from_chat_id: i64,
        message_ids: Vec<i64>,
        options: ForwardOptions,
    ) -> Result<usize, ClientError> {
        let open_is_source = self.shared.store.open_chat_id_i64() == from_chat_id;
        for &mid in &message_ids {
            if open_is_source
                && self
                    .shared
                    .store
                    .get_message(mid)
                    .is_some_and(|m| !m.can_be_forwarded())
            {
                return Err(ClientError::new(400, "CHAT_FORWARDS_RESTRICTED"));
            }
        }
        let persisted = self
            .shared
            .db
            .load_messages_by_id(from_chat_id, &message_ids)
            .await?;
        for msg in persisted {
            if !msg.can_be_forwarded() {
                return Err(ClientError::new(400, "CHAT_FORWARDS_RESTRICTED"));
            }
        }
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("messages.forwardMessages", RequestLane::Interactive, || {
                let t = transport.clone();
                let ids = message_ids.clone();
                let opts = options.clone();
                async move { t.forward_messages(chat_id, from_chat_id, ids, opts).await }
            })
            .await
    }

    /// Lists active sessions.
    pub async fn active_sessions(&self) -> Result<Vec<SessionEntry>, ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute(
                "account.getAuthorizations",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    async move { t.active_sessions().await }
                },
            )
            .await
    }

    /// Terminates one active session.
    pub async fn terminate_session(&self, session_id: i64) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute(
                "account.resetAuthorization",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    async move { t.terminate_session(session_id).await }
                },
            )
            .await
    }

    /// Terminates all other active sessions.
    pub async fn terminate_other_sessions(&self) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("auth.resetAuthorizations", RequestLane::Interactive, || {
                let t = transport.clone();
                async move { t.terminate_other_sessions().await }
            })
            .await
    }

    /// Fetches local cache / database storage usage.
    pub async fn storage_usage(&self) -> Result<StorageUsage, ClientError> {
        self.shared.files.storage_usage().await
    }

    /// Clears cached files for `chat_id` or globally.
    pub async fn clear_cache(&self, chat_id: Option<i64>) -> Result<i64, ClientError> {
        self.shared.files.clear_cache(chat_id).await
    }

    /// Trims cached files by maximum size and age.
    pub async fn trim_cache(&self, max_size: i64, max_age: i32) -> Result<i64, ClientError> {
        self.shared.files.trim_cache(max_size, max_age).await
    }

    /// Confirms an unconfirmed login session.
    pub async fn confirm_session(&self, session_id: i64) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute(
                "account.changeAuthorizationSettings",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    async move { t.confirm_session(session_id).await }
                },
            )
            .await
    }

    /// Applies a profile edit for the logged-in user.
    pub async fn change_profile(&self, change: &ProfileChange) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        let change = change.clone();
        self.shared
            .scheduler
            .execute("account.updateProfile", RequestLane::Interactive, || {
                let t = transport.clone();
                let c = change.clone();
                async move { t.change_profile(c).await }
            })
            .await
    }

    /// Loads full profile info for `chat_id` into [`Store`].
    pub async fn load_profile(&self, chat_id: i64) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        let loaded = self
            .shared
            .scheduler
            .execute("users.getFullUser", RequestLane::Interactive, || {
                let t = transport.clone();
                async move { t.load_profile(chat_id).await }
            })
            .await?;
        if let Some(user) = loaded.user {
            self.shared.db.upsert_user(&user, unix_now()).await?;
            self.shared.store.users().insert(user.id, user);
        }
        if let Some((uid, full)) = loaded.user_full {
            self.shared.store.users_full_info().insert(uid, full);
        }
        if let Some(bg) = loaded.basic_group {
            self.shared.store.basic_groups().insert(bg.id, bg);
        }
        if let Some((gid, full)) = loaded.basic_group_full {
            self.shared.store.basic_groups_full_info().insert(gid, full);
        }
        if let Some(sg) = loaded.supergroup {
            self.shared.store.supergroups().insert(sg.id, sg);
        }
        if let Some((gid, full)) = loaded.supergroup_full {
            self.shared.store.supergroups_full_info().insert(gid, full);
        }
        Ok(())
    }

    /// Fetches topics of a forum chat, updating `engine.db` and falling back offline.
    pub async fn get_forum_topics(&self, chat_id: i64) -> Result<Vec<TopicEntry>, ClientError> {
        let transport = self.shared.transport.clone();
        match self
            .shared
            .scheduler
            .execute("channels.getForumTopics", RequestLane::Interactive, || {
                let t = transport.clone();
                async move { t.get_forum_topics(chat_id).await }
            })
            .await
        {
            Ok(topics) => {
                for topic in &topics {
                    let _ = self.shared.db.upsert_topic(topic).await;
                }
                Ok(topics)
            }
            Err(err) => {
                let cached = self.shared.db.load_topics(chat_id).await?;
                if cached.is_empty() {
                    Err(err)
                } else {
                    Ok(cached)
                }
            }
        }
    }

    /// Fetches a batch of chat or forum-topic history, persisting into `engine.db`
    /// and falling back to cached messages when offline.
    pub async fn get_chat_history_batch(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        from_message_id: i64,
        offset: i32,
        limit: i32,
    ) -> (Vec<MessageEntry>, bool) {
        let transport = self.shared.transport.clone();
        let cached = self
            .shared
            .db
            .load_messages(chat_id, topic_id, from_message_id, limit.max(0) as usize)
            .await
            .unwrap_or_default();
        match self
            .shared
            .scheduler
            .execute("messages.getHistory", RequestLane::Interactive, || {
                let t = transport.clone();
                async move {
                    t.get_history(chat_id, topic_id, from_message_id, offset, limit)
                        .await
                }
            })
            .await
        {
            Ok(messages) => {
                let _ = self
                    .shared
                    .db
                    .upsert_messages(chat_id, topic_id, &messages)
                    .await;
                if offset == 0 {
                    let newest_stored = cached.last().map_or(0, MessageEntry::id);
                    self.forget_missing(
                        chat_id,
                        topic_id,
                        from_message_id,
                        newest_stored,
                        &messages,
                    )
                    .await;
                }
                let has_more = messages.len() >= limit.max(1) as usize;
                (messages, has_more)
            }
            Err(_) => {
                let has_more = cached.len() >= limit.max(1) as usize;
                (cached, has_more)
            }
        }
    }

    /// Forgets the stored messages that a `page` of history before `before_id` (0: the newest)
    /// spans and doesn't have, as they were deleted while tgrs wasn't running. `newest_stored` is
    /// the newest message stored before the page was asked for: what came later isn't missing.
    async fn forget_missing(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        before_id: i64,
        newest_stored: i64,
        page: &[MessageEntry],
    ) {
        let ids: HashSet<i64> = page.iter().map(MessageEntry::id).collect();
        let oldest = ids.iter().copied().min().unwrap_or(1);
        let newest = ids.iter().copied().max().unwrap_or(0).max(newest_stored);
        let newest = if before_id > 0 {
            newest.min(before_id - 1)
        } else {
            newest
        };
        let stored = self
            .shared
            .db
            .message_ids(chat_id, topic_id, oldest..=newest);
        let mut missing = stored.await.unwrap_or_default();
        missing.retain(|id| !ids.contains(id));
        if missing.is_empty() {
            return;
        }
        let update = EngineUpdate::MessagesDeleted {
            chat_id,
            message_ids: missing,
            pts: None,
            pts_count: 0,
        };
        match self.shared.applier.apply(update).await {
            Ok(outcome) => self.shared.settle(outcome).await,
            Err(err) => tracing::warn!(chat_id, %err, "couldn't forget deleted messages"),
        }
    }

    /// Searches messages in `chat_id` (falling back to local DB search when offline).
    pub async fn search_chat_messages(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
        query: String,
        filter: ChatSearchFilter,
        limit: i32,
    ) -> Result<Vec<MessageEntry>, ClientError> {
        let transport = self.shared.transport.clone();
        let q = query.clone();
        let f = filter.clone();
        match self
            .shared
            .scheduler
            .execute("messages.search", RequestLane::Interactive, || {
                let t = transport.clone();
                let q = q.clone();
                let f = f.clone();
                async move { t.search_chat_messages(chat_id, topic, q, f, limit).await }
            })
            .await
        {
            Ok(msgs) => Ok(msgs),
            Err(_) => {
                let hits = self
                    .shared
                    .db
                    .search_messages(Some(chat_id), &query, limit.max(0) as usize)
                    .await?;
                Ok(hits
                    .into_iter()
                    .map(|(_, m)| m)
                    .filter(|m| filter.matches(m))
                    .collect())
            }
        }
    }

    /// Searches messages globally across chats (falling back to local DB search when offline).
    pub async fn search_global_messages(
        &self,
        query: String,
        limit: i32,
    ) -> Result<Vec<(i64, MessageEntry)>, ClientError> {
        let transport = self.shared.transport.clone();
        let q = query.clone();
        match self
            .shared
            .scheduler
            .execute("messages.searchGlobal", RequestLane::Interactive, || {
                let t = transport.clone();
                let q = q.clone();
                async move { t.search_global_messages(q, limit).await }
            })
            .await
        {
            Ok(hits) => Ok(hits),
            Err(_) => Ok(self
                .shared
                .db
                .search_messages(None, &query, limit.max(0) as usize)
                .await?),
        }
    }

    /// Finds the next unread mention or reply in `chat_id`.
    pub async fn next_unread_mention(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
    ) -> Result<Option<MessageEntry>, ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute(
                "messages.getUnreadMentions",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    async move { t.next_unread_mention(chat_id, topic).await }
                },
            )
            .await
    }

    /// Finds the next message with an unread reaction in `chat_id`.
    pub async fn next_unread_reaction(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
    ) -> Result<Option<MessageEntry>, ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute(
                "messages.getUnreadReactions",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    async move { t.next_unread_reaction(chat_id, topic).await }
                },
            )
            .await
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
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("messages.search", RequestLane::Interactive, || {
                let t = transport.clone();
                async move {
                    t.search_shared_media(chat_id, topic, filter, from_message_id, limit)
                        .await
                }
            })
            .await
    }

    /// Counts the shared media of each kind in a chat or topic.
    pub async fn count_shared_media(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
    ) -> Result<MediaCounts, ClientError> {
        let transport = self.shared.transport.clone();
        let lane = RequestLane::Interactive;
        let counted = self.shared.scheduler.execute("messages.search", lane, || {
            let t = transport.clone();
            async move { t.count_shared_media(chat_id, topic).await }
        });
        counted.await
    }

    /// Fetches all pinned messages in a chat or topic.
    pub async fn fetch_all_pinned_messages(
        &self,
        chat_id: i64,
        topic: Option<MessageTopicRef>,
    ) -> Vec<MessageEntry> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("messages.searchPinned", RequestLane::Interactive, || {
                let t = transport.clone();
                async move { t.fetch_pinned(chat_id, topic).await }
            })
            .await
            .unwrap_or_default()
    }

    /// Queries an inline bot by username.
    pub async fn query_inline_bot(
        &self,
        chat_id: i64,
        bot_username: &str,
        query: &str,
        offset: &str,
    ) -> Result<InlineQueryResponse, ClientError> {
        let transport = self.shared.transport.clone();
        let u = bot_username.to_owned();
        let q = query.to_owned();
        let o = offset.to_owned();
        self.shared
            .scheduler
            .execute(
                "messages.getInlineBotResults",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    let u = u.clone();
                    let q = q.clone();
                    let o = o.clone();
                    async move { t.query_inline_bot(chat_id, &u, &q, &o).await }
                },
            )
            .await
    }

    /// Sends a chosen inline query result.
    pub async fn send_inline_query_result(
        &self,
        to: Destination,
        query_id: i64,
        result_id: String,
    ) -> Result<MessageEntry, ClientError> {
        let transport = self.shared.transport.clone();
        let entry = self
            .shared
            .scheduler
            .execute(
                "messages.sendInlineBotResult",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    let dest = to.clone();
                    let rid = result_id.clone();
                    async move { t.send_inline_query_result(dest, query_id, rid).await }
                },
            )
            .await?;
        let topic_id = to.topic.map(MessageTopicRef::forum_topic_id);
        self.shared
            .db
            .upsert_messages(to.chat_id, topic_id, std::slice::from_ref(&entry))
            .await?;
        Ok(entry)
    }

    /// Sends a text message through the persistent send queue (`Pending` -> `Sending` -> confirmed / `Failed`).
    pub async fn send_message(
        &self,
        to: Destination,
        message: String,
    ) -> Result<MessageEntry, ClientError> {
        let local_id = self.shared.next_local_id.fetch_sub(1, Ordering::Relaxed);
        let topic_id = to.topic.map(MessageTopicRef::forum_topic_id);
        let queued = QueuedSend {
            local_id,
            chat_id: to.chat_id,
            topic_id,
            reply_to: to.reply_to,
            reply_quote: to.reply_quote.map(Into::into),
            link_preview: to.link_preview.into(),
            silent: to.silent,
            text: message.clone(),
            state: SendQueueState::Pending,
            error: String::new(),
            created_at: unix_now(),
            attempts: 0,
        };
        self.shared.db.enqueue_send(&queued).await?;
        self.dispatch_queued_send(queued).await
    }

    /// Retries all `Pending` and `Failed` messages persisted in the send queue.
    pub async fn flush_send_queue(&self) -> Result<Vec<MessageEntry>, ClientError> {
        let queue = self.shared.db.load_send_queue().await?;
        let mut sent = Vec::new();
        for item in queue {
            if let Ok(entry) = self.dispatch_queued_send(item).await {
                sent.push(entry);
            }
        }
        Ok(sent)
    }

    /// Returns the current persisted outgoing send queue (`Pending` / `Sending` / `Failed`).
    pub async fn pending_sends(&self) -> Result<Vec<QueuedSend>, ClientError> {
        Ok(self.shared.db.load_send_queue().await?)
    }

    async fn dispatch_queued_send(&self, item: QueuedSend) -> Result<MessageEntry, ClientError> {
        let next_attempts = item.attempts + 1;
        self.shared
            .db
            .update_send_state(item.local_id, SendQueueState::Sending, "", next_attempts)
            .await?;

        let dest = Destination {
            chat_id: item.chat_id,
            topic: item.topic_id.map(MessageTopicRef::Forum),
            reply_to: item.reply_to,
            reply_quote: item.reply_quote.map(Into::into),
            silent: item.silent,
            link_preview: item.link_preview.into(),
            ..Destination::default()
        };
        let transport = self.shared.transport.clone();
        let text = item.text.clone();
        match self
            .shared
            .scheduler
            .execute("messages.sendMessage", RequestLane::Interactive, || {
                let t = transport.clone();
                let d = dest.clone();
                let body = text.clone();
                async move { t.send_message(d, body).await }
            })
            .await
        {
            Ok(entry) => {
                self.shared.db.remove_send(item.local_id).await?;
                let outcome = self
                    .shared
                    .applier
                    .apply(EngineUpdate::NewMessage {
                        chat_id: item.chat_id,
                        topic: dest.topic,
                        message: entry.clone(),
                        pts: None,
                        pts_count: 0,
                        silent: item.silent,
                        chat_order: None,
                    })
                    .await?;
                self.shared.emit(outcome.notifications);
                Ok(entry)
            }
            Err(err) => {
                self.shared
                    .db
                    .update_send_state(
                        item.local_id,
                        SendQueueState::Failed,
                        &err.message,
                        next_attempts,
                    )
                    .await?;
                Err(err)
            }
        }
    }

    /// Uploads and sends local files.
    pub async fn send_files(
        &self,
        to: Destination,
        file_paths: Vec<String>,
        caption: String,
        send_as: SendAs,
    ) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        let sent = self
            .shared
            .scheduler
            .execute("messages.sendMedia", RequestLane::Media, || {
                let t = transport.clone();
                let d = to.clone();
                let paths = file_paths.clone();
                let cap = caption.clone();
                async move { t.send_files(d, paths, cap, send_as).await }
            })
            .await?;
        let topic_id = to.topic.map(MessageTopicRef::forum_topic_id);
        self.shared
            .db
            .upsert_messages(to.chat_id, topic_id, &sent)
            .await?;
        Ok(())
    }

    /// Sends a sticker.
    pub async fn send_sticker(
        &self,
        to: Destination,
        sticker: &StickerEntry,
    ) -> Result<MessageEntry, ClientError> {
        let transport = self.shared.transport.clone();
        let sticker = sticker.clone();
        let entry = self
            .shared
            .scheduler
            .execute("messages.sendMedia", RequestLane::Interactive, || {
                let t = transport.clone();
                let d = to.clone();
                let s = sticker.clone();
                async move { t.send_sticker(d, s).await }
            })
            .await?;
        let topic_id = to.topic.map(MessageTopicRef::forum_topic_id);
        self.shared
            .db
            .upsert_messages(to.chat_id, topic_id, std::slice::from_ref(&entry))
            .await?;
        Ok(entry)
    }

    /// Lists installed sticker sets (and recent stickers).
    pub async fn get_sticker_sets(&self) -> Result<Vec<StickerSetEntry>, ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("messages.getAllStickers", RequestLane::Interactive, || {
                let t = transport.clone();
                async move { t.get_sticker_sets().await }
            })
            .await
    }

    /// Loads one sticker set with all stickers.
    pub async fn get_sticker_set(&self, set_id: i64) -> Result<StickerSetEntry, ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("messages.getStickerSet", RequestLane::Interactive, || {
                let t = transport.clone();
                async move { t.get_sticker_set(set_id).await }
            })
            .await
    }

    /// Edits a message in the open chat.
    pub async fn edit_message(&self, message_id: i64, message: String) -> Result<(), ClientError> {
        let chat_id = self.shared.store.open_chat_id_i64();
        let transport = self.shared.transport.clone();
        let body = message.clone();
        self.shared
            .scheduler
            .execute("messages.editMessage", RequestLane::Interactive, || {
                let t = transport.clone();
                let b = body.clone();
                async move { t.edit_message(chat_id, message_id, b).await }
            })
            .await?;
        if let Some(mut existing) = self.shared.store.get_message(message_id) {
            let (plain, entities) = crate::transport::grammers::parse_outgoing_markdown(&message);
            let styled =
                crate::transport::grammers::format_tl_entities(&plain, entities.as_deref());
            let content_type = existing.content_type().clone();
            let link_preview = existing.link_preview().cloned().map(Box::new);
            let lines = match &content_type {
                tgrs_core::model::MessageContentType::Media(media) => {
                    let mut out = vec![vec![tgrs_core::model::TextSpan::plain(media.summary())]];
                    out.extend(styled);
                    out
                }
                _ => {
                    if styled.is_empty() {
                        vec![vec![tgrs_core::model::TextSpan::plain("")]]
                    } else {
                        styled
                    }
                }
            };
            existing.set_parsed_content(lines, content_type, link_preview);
            existing.set_is_edited(true);
            let outcome = self
                .shared
                .applier
                .apply(EngineUpdate::MessageEdited {
                    chat_id,
                    message: existing,
                    pts: None,
                    pts_count: 0,
                })
                .await?;
            self.shared.emit(outcome.notifications);
        }
        Ok(())
    }

    /// Replaces the media attachment of an existing sent message.
    pub async fn edit_message_media(
        &self,
        chat_id: i64,
        message_id: i64,
        path: String,
        send_as: SendAs,
        caption: String,
    ) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("messages.editMessage", RequestLane::Interactive, || {
                let t = transport.clone();
                let p = path.clone();
                let c = caption.clone();
                async move {
                    t.edit_message_media(chat_id, message_id, p, send_as, c)
                        .await
                }
            })
            .await
    }

    /// Deletes messages in `chat_id`.
    pub async fn delete_messages(&self, chat_id: i64, message_ids: Vec<i64>, revoke: bool) {
        let transport = self.shared.transport.clone();
        let ids = message_ids.clone();
        if self
            .shared
            .scheduler
            .execute("messages.deleteMessages", RequestLane::Interactive, || {
                let t = transport.clone();
                let ids = ids.clone();
                async move { t.delete_messages(chat_id, ids, revoke).await }
            })
            .await
            .is_ok()
            && let Ok(outcome) = self
                .shared
                .applier
                .apply(EngineUpdate::MessagesDeleted {
                    chat_id,
                    message_ids,
                    pts: None,
                    pts_count: 0,
                })
                .await
        {
            self.shared.settle(outcome).await;
        }
    }

    /// Lists available emoji reactions for a message.
    pub async fn available_reactions(
        &self,
        chat_id: i64,
        message_id: i64,
    ) -> Result<Vec<String>, ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute(
                "messages.getAvailableReactions",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    async move { t.available_reactions(chat_id, message_id).await }
                },
            )
            .await
    }

    /// Adds or removes a reaction on a message.
    pub async fn set_reaction(
        &self,
        chat_id: i64,
        message_id: i64,
        emoji: String,
        add: bool,
    ) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("messages.sendReaction", RequestLane::Interactive, || {
                let t = transport.clone();
                let e = emoji.clone();
                async move { t.set_reaction(chat_id, message_id, e, add).await }
            })
            .await
    }

    /// Pins or unpins a message.
    pub async fn set_pinned(
        &self,
        chat_id: i64,
        message_id: i64,
        pinned: bool,
        options: PinOptions,
    ) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute(
                "messages.updatePinnedMessage",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    async move { t.set_pinned(chat_id, message_id, pinned, options).await }
                },
            )
            .await?;
        let outcome = self
            .shared
            .applier
            .apply(EngineUpdate::MessagePinned {
                chat_id,
                message_id,
                is_pinned: pinned,
            })
            .await?;
        self.shared.emit(outcome.notifications);
        Ok(())
    }

    /// Fetches a message's public HTTPS link.
    pub async fn message_link(&self, chat_id: i64, message_id: i64) -> Result<String, ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute(
                "channels.exportMessageLink",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    async move { t.message_link(chat_id, message_id).await }
                },
            )
            .await
    }

    /// No-op for `tgrs-engine` (TDLib-specific option).
    pub async fn use_quick_ack(&self) {}

    /// Reports the user online (always sent per Telegram API terms §1.4).
    pub async fn online(&self) {
        let transport = self.shared.transport.clone();
        let _ = self
            .shared
            .scheduler
            .execute("account.updateStatus", RequestLane::Background, || {
                let t = transport.clone();
                async move { t.set_online(true).await }
            })
            .await;
    }

    /// Reports the user offline.
    pub async fn offline(&self) {
        let transport = self.shared.transport.clone();
        let _ = self
            .shared
            .scheduler
            .execute("account.updateStatus", RequestLane::Background, || {
                let t = transport.clone();
                async move { t.set_online(false).await }
            })
            .await;
    }

    /// No-op for `tgrs-engine` (TDLib-specific option).
    pub async fn disable_animated_emoji(&self, _disable: bool) {}

    /// No-op for `tgrs-engine` (notifications arrive via MTProto updates).
    pub async fn enable_notifications(&self) {}

    /// Fetches official Telegram sponsored messages for a public channel (terms §3.3).
    #[cfg(feature = "sponsored-messages")]
    pub async fn get_chat_sponsored_messages(
        &self,
        chat_id: i64,
    ) -> Result<Vec<SponsoredMessage>, ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute(
                "messages.getSponsoredMessages",
                RequestLane::Background,
                || {
                    let t = transport.clone();
                    async move { t.get_sponsored_messages(chat_id).await }
                },
            )
            .await
    }

    /// Reports that a sponsored message was viewed.
    #[cfg(feature = "sponsored-messages")]
    pub async fn view_sponsored_message(&self, chat_id: i64, message_id: i64) {
        let transport = self.shared.transport.clone();
        let _ = self
            .shared
            .scheduler
            .execute(
                "messages.viewSponsoredMessage",
                RequestLane::Background,
                || {
                    let t = transport.clone();
                    async move { t.view_sponsored_message(chat_id, message_id).await }
                },
            )
            .await;
    }

    /// Reports that a sponsored message was clicked.
    #[cfg(feature = "sponsored-messages")]
    pub async fn click_sponsored_message(
        &self,
        chat_id: i64,
        message_id: i64,
        is_media_click: bool,
    ) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute(
                "messages.clickSponsoredMessage",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    async move {
                        t.click_sponsored_message(chat_id, message_id, is_media_click)
                            .await
                    }
                },
            )
            .await
    }

    /// Mutes `chat_id` for `duration_secs` (`0` = unmute).
    #[cfg(feature = "timed-ttl")]
    pub async fn mute_chat_for(&self, chat_id: i64, duration_secs: i32) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute(
                "account.updateNotifySettings",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    async move { t.mute_chat_for(chat_id, duration_secs).await }
                },
            )
            .await?;
        let outcome = self
            .shared
            .applier
            .apply(EngineUpdate::ChatMuted {
                chat_id,
                is_muted: duration_secs > 0,
            })
            .await?;
        self.shared.settle(outcome).await;
        Ok(())
    }

    /// Sets per-chat auto-delete TTL (seconds; `0` disables).
    #[cfg(feature = "timed-ttl")]
    pub async fn set_chat_auto_delete_time(
        &self,
        chat_id: i64,
        ttl_secs: i32,
    ) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("messages.setHistoryTTL", RequestLane::Interactive, || {
                let t = transport.clone();
                async move { t.set_chat_auto_delete_time(chat_id, ttl_secs).await }
            })
            .await
    }

    /// Gets the global default auto-delete TTL (seconds).
    #[cfg(feature = "timed-ttl")]
    pub async fn get_default_auto_delete_time(&self) -> Result<i32, ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute(
                "messages.getDefaultHistoryTTL",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    async move { t.get_default_auto_delete_time().await }
                },
            )
            .await
    }

    /// Sets the global default auto-delete TTL (seconds).
    #[cfg(feature = "timed-ttl")]
    pub async fn set_default_auto_delete_time(&self, ttl_secs: i32) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute(
                "messages.setDefaultHistoryTTL",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    async move { t.set_default_auto_delete_time(ttl_secs).await }
                },
            )
            .await
    }

    /// Gets the account self-destruct inactivity period in days.
    #[cfg(feature = "timed-ttl")]
    pub async fn get_account_ttl_days(&self) -> Result<i32, ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("account.getAccountTTL", RequestLane::Interactive, || {
                let t = transport.clone();
                async move { t.get_account_ttl_days().await }
            })
            .await
    }

    /// Sets the account self-destruct inactivity period in days.
    #[cfg(feature = "timed-ttl")]
    pub async fn set_account_ttl_days(&self, days: i32) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("account.setAccountTTL", RequestLane::Interactive, || {
                let t = transport.clone();
                async move { t.set_account_ttl_days(days).await }
            })
            .await
    }

    /// Lists users who read `message_id` in `chat_id`.
    #[cfg(feature = "timed-ttl")]
    pub async fn get_message_read_participants(
        &self,
        chat_id: i64,
        message_id: i64,
    ) -> Result<Vec<tgrs_core::model::ReadParticipant>, ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute(
                "messages.getMessageReadParticipants",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    async move { t.get_message_read_participants(chat_id, message_id).await }
                },
            )
            .await
    }

    /// Lists all contacts in the user's Telegram address book.
    #[cfg(feature = "contacts")]
    pub async fn get_contacts(&self) -> Result<Vec<tgrs_core::model::ContactRecord>, ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("contacts.getContacts", RequestLane::Interactive, || {
                let t = transport.clone();
                async move { t.get_contacts().await }
            })
            .await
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
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("contacts.addContact", RequestLane::Interactive, || {
                let t = transport.clone();
                let (p, f, l) = (phone.clone(), first_name.clone(), last_name.clone());
                async move { t.add_contact(user_id, p, f, l).await }
            })
            .await
    }

    /// Deletes a Telegram contact by user id.
    #[cfg(feature = "contacts")]
    pub async fn delete_contact(&self, user_id: i64) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("contacts.deleteContacts", RequestLane::Interactive, || {
                let t = transport.clone();
                async move { t.delete_contact(user_id).await }
            })
            .await
    }

    /// Shares a contact card into `to`.
    #[cfg(feature = "contacts")]
    pub async fn share_contact(
        &self,
        to: Destination,
        contact: tgrs_core::model::MessageContact,
    ) -> Result<MessageEntry, ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("messages.sendMedia", RequestLane::Interactive, || {
                let t = transport.clone();
                let d = to.clone();
                let c = contact.clone();
                async move { t.share_contact(d, c).await }
            })
            .await
    }

    /// Sends a scheduled message to `to`.
    #[cfg(feature = "scheduled-messages")]
    pub async fn send_scheduled_message(
        &self,
        to: Destination,
        text: String,
        spec: tgrs_core::model::ScheduleSpec,
    ) -> Result<MessageEntry, ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("messages.sendMessage", RequestLane::Interactive, || {
                let t = transport.clone();
                let d = to.clone();
                let txt = text.clone();
                async move { t.send_scheduled_message(d, txt, spec).await }
            })
            .await
    }

    /// Lists pending scheduled messages for `chat_id`.
    #[cfg(feature = "scheduled-messages")]
    pub async fn get_scheduled_messages(
        &self,
        chat_id: i64,
    ) -> Result<Vec<tgrs_core::model::ScheduledMessageEntry>, ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute(
                "messages.getScheduledHistory",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    async move { t.get_scheduled_messages(chat_id).await }
                },
            )
            .await
    }

    /// Immediately dispatches pending scheduled messages.
    #[cfg(feature = "scheduled-messages")]
    pub async fn send_scheduled_now(
        &self,
        chat_id: i64,
        message_ids: Vec<i64>,
    ) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute(
                "messages.sendScheduledMessages",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    let ids = message_ids.clone();
                    async move { t.send_scheduled_now(chat_id, ids).await }
                },
            )
            .await
    }

    /// Deletes pending scheduled messages.
    #[cfg(feature = "scheduled-messages")]
    pub async fn delete_scheduled_messages(
        &self,
        chat_id: i64,
        message_ids: Vec<i64>,
    ) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute(
                "messages.deleteScheduledMessages",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    let ids = message_ids.clone();
                    async move { t.delete_scheduled_messages(chat_id, ids).await }
                },
            )
            .await
    }

    /// Presses a bot inline keyboard callback button and returns the bot's answer.
    #[cfg(feature = "bot-keyboards")]
    pub async fn get_bot_callback_answer(
        &self,
        chat_id: i64,
        message_id: i64,
        data: Vec<u8>,
    ) -> Result<tgrs_core::model::CallbackAnswer, ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute(
                "messages.getBotCallbackAnswer",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    let payload = data.clone();
                    async move {
                        t.get_bot_callback_answer(chat_id, message_id, payload)
                            .await
                    }
                },
            )
            .await
    }

    /// Lists websites logged in via Telegram Login Widget.
    #[cfg(feature = "extended-profile")]
    pub async fn get_web_authorizations(
        &self,
    ) -> Result<Vec<tgrs_core::model::WebAuthorization>, ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute(
                "account.getWebAuthorizations",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    async move { t.get_web_authorizations().await }
                },
            )
            .await
    }

    /// Disconnects one website authorization.
    #[cfg(feature = "extended-profile")]
    pub async fn reset_web_authorization(&self, hash: i64) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute(
                "account.resetWebAuthorization",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    async move { t.reset_web_authorization(hash).await }
                },
            )
            .await
    }

    /// Disconnects all website authorizations.
    #[cfg(feature = "extended-profile")]
    pub async fn reset_all_web_authorizations(&self) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute(
                "account.resetWebAuthorizations",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    async move { t.reset_all_web_authorizations().await }
                },
            )
            .await
    }

    /// Updates or clears the logged-in user's birthday.
    #[cfg(feature = "extended-profile")]
    pub async fn update_birthday(
        &self,
        birthday: Option<tgrs_core::model::Birthdate>,
    ) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("account.updateBirthday", RequestLane::Interactive, || {
                let t = transport.clone();
                async move { t.update_birthday(birthday).await }
            })
            .await
    }

    /// Links or unlinks a personal channel on the user's profile.
    #[cfg(feature = "extended-profile")]
    pub async fn update_personal_channel(
        &self,
        channel_id: Option<i64>,
    ) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute(
                "account.updatePersonalChannel",
                RequestLane::Interactive,
                || {
                    let t = transport.clone();
                    async move { t.update_personal_channel(channel_id).await }
                },
            )
            .await
    }

    /// Sets or clears the user's profile accent color.
    #[cfg(feature = "extended-profile")]
    pub async fn update_profile_color(&self, color_id: Option<i32>) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("account.updateColor", RequestLane::Interactive, || {
                let t = transport.clone();
                async move { t.update_profile_color(color_id).await }
            })
            .await
    }

    /// Lists cloud themes installed or available on the account.
    #[cfg(feature = "tdesktop-theme")]
    pub async fn get_cloud_themes(&self) -> Result<Vec<tgrs_core::model::CloudTheme>, ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("account.getThemes", RequestLane::Interactive, || {
                let t = transport.clone();
                async move { t.get_cloud_themes().await }
            })
            .await
    }

    /// Installs a cloud theme on the account.
    #[cfg(feature = "tdesktop-theme")]
    pub async fn install_cloud_theme(
        &self,
        id: i64,
        access_hash: i64,
        is_dark: bool,
    ) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("account.installTheme", RequestLane::Interactive, || {
                let t = transport.clone();
                async move { t.install_cloud_theme(id, access_hash, is_dark).await }
            })
            .await
    }

    /// Creates a new Telegram Cloud Theme.
    #[cfg(feature = "tdesktop-theme")]
    pub async fn create_cloud_theme(
        &self,
        draft: tgrs_core::model::CloudThemeDraft,
    ) -> Result<tgrs_core::model::CloudTheme, ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("account.createTheme", RequestLane::Interactive, || {
                let t = transport.clone();
                let d = draft.clone();
                async move { t.create_cloud_theme(d).await }
            })
            .await
    }

    /// Updates an existing Telegram Cloud Theme.
    #[cfg(feature = "tdesktop-theme")]
    pub async fn update_cloud_theme(
        &self,
        id: i64,
        access_hash: i64,
        draft: tgrs_core::model::CloudThemeDraft,
    ) -> Result<tgrs_core::model::CloudTheme, ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("account.updateTheme", RequestLane::Interactive, || {
                let t = transport.clone();
                let d = draft.clone();
                async move { t.update_cloud_theme(id, access_hash, d).await }
            })
            .await
    }

    /// Saves or unsaves a cloud theme on the account.
    #[cfg(feature = "tdesktop-theme")]
    pub async fn save_cloud_theme(
        &self,
        id: i64,
        access_hash: i64,
        unsave: bool,
    ) -> Result<(), ClientError> {
        let transport = self.shared.transport.clone();
        self.shared
            .scheduler
            .execute("account.saveTheme", RequestLane::Interactive, || {
                let t = transport.clone();
                async move { t.save_cloud_theme(id, access_hash, unsave).await }
            })
            .await
    }
}

/// File transfer handle for `tgrs-engine`.
#[derive(Debug, Clone)]
pub struct Files {
    manager: FileManager,
}

impl Files {
    /// Pauses an active download, keeping partial data.
    pub async fn pause(&self, file_id: i32) -> Result<(), ClientError> {
        self.manager.pause(file_id).await
    }

    /// Cancels an active download and removes partial data.
    pub async fn cancel(&self, file_id: i32) -> Result<(), ClientError> {
        self.manager.cancel(file_id).await
    }

    /// Downloads a file to completion and returns its local path.
    pub async fn download(&self, file_id: i32) -> Result<String, ClientError> {
        self.manager.download(file_id).await
    }
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}
