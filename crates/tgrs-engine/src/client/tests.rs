use std::sync::Arc;

use tgrs_core::client::{
    Authenticator, BackendKind, ClientParams, Detour, Login, LoginDetails, Unattended,
};
use tgrs_core::model::{
    Audience, ChatPeerKind, ChatPosition, ChatRecord, Destination, Media, MediaFile, MediaKind,
    MessageEntry, NotificationOption, NotificationScope, NotificationTarget, PrivacyRules,
    PrivacySetting, ProfileChange, StickerEntry, StickerSetEntry, TdChatList, TdMessageSender,
    TopicEntry,
};
use tgrs_core::store::Store;

use crate::db::{EngineDb, SendQueueState};
use crate::scheduler::RequestScheduler;
use crate::transport::fake::FakeTransport;

use super::*;

fn test_params(dir: &std::path::Path, key: &str) -> ClientParams {
    ClientParams {
        backend: BackendKind::Grammers,
        api_id: 1,
        api_hash: "test-hash".into(),
        database_dir: dir.to_path_buf(),
        database_encryption_key: key.into(),
        use_file_database: true,
        use_chat_info_database: true,
        use_message_database: true,
        use_test_dc: true,
        system_language_code: "en".into(),
        device_model: "Linux".into(),
        system_version: "Linux".into(),
        application_version: "0.3.0".into(),
        proxy: None,
    }
}

struct ScriptedAuth {
    login: Login,
    code: String,
    email: String,
    email_code: String,
    password: String,
    qr_links: Vec<String>,
    errors: Vec<String>,
    detours: Vec<Detour>,
    told: Vec<LoginDetails>,
    needed: Vec<LoginDetails>,
    /// How often it waits for Telegram to be reached.
    patience: usize,
    /// What it switches on when its patience ends.
    network: Option<FakeTransport>,
}

impl ScriptedAuth {
    fn phone(number: &str, code: &str) -> Self {
        Self {
            login: Login::PhoneNumber(number.into()),
            code: code.into(),
            email: "user@example.org".into(),
            email_code: "654321".into(),
            password: "2fa-password".into(),
            qr_links: Vec::new(),
            errors: Vec::new(),
            detours: Vec::new(),
            told: Vec::new(),
            needed: Vec::new(),
            patience: 0,
            network: None,
        }
    }

    fn qr() -> Self {
        Self {
            login: Login::QrCode,
            ..Self::phone("", "")
        }
    }
}

impl Authenticator for ScriptedAuth {
    fn sign_in_needed(&mut self, details: LoginDetails) {
        self.needed.push(details);
    }
    fn login(&mut self) -> Login {
        self.login.clone()
    }
    fn code(&mut self) -> String {
        self.code.clone()
    }
    fn email_address(&mut self) -> String {
        self.email.clone()
    }
    fn email_code(&mut self) -> String {
        self.email_code.clone()
    }
    fn password(&mut self) -> String {
        self.password.clone()
    }
    fn registration(&mut self) -> (String, String) {
        ("New".into(), "User".into())
    }
    fn confirm_link(&mut self, link: &str) {
        self.qr_links.push(link.to_owned());
    }
    fn report_error(&mut self, message: &str) {
        self.errors.push(message.to_owned());
    }
    fn told(&mut self, details: LoginDetails) {
        self.told.push(details);
    }
    fn detour(&mut self) -> Option<Detour> {
        self.detours.pop()
    }
    fn unreachable(&mut self, message: &str) -> bool {
        self.errors.push(message.to_owned());
        if self.patience == 0 {
            return false;
        }
        self.patience -= 1;
        if self.patience == 0
            && let Some(network) = &self.network
        {
            network.state().offline = false;
        }
        true
    }
}

#[test]
fn auth_challenge_debug_redacts_auth_key_and_qr_link() {
    // Regression: AuthChallenge previously derived Debug and could print raw MTProto auth_key bytes.
    let challenge = AuthChallenge::Authorized {
        user: tgrs_core::model::UserRecord {
            id: 7,
            ..Default::default()
        },
        dc_id: 2,
        auth_key: zeroize::Zeroizing::new(vec![0xAB; 256]),
    };
    let rendered = format!("{challenge:?}");
    assert!(!rendered.contains("171"), "{rendered}");
    assert!(rendered.contains("<redacted: 256 bytes>"), "{rendered}");

    let qr = AuthChallenge::WaitQrConfirmation {
        link: "tg://login?token=super-secret-qr-token".into(),
    };
    let qr_dbg = format!("{qr:?}");
    assert!(!qr_dbg.contains("super-secret-qr-token"), "{qr_dbg}");
    assert!(qr_dbg.contains("<redacted>"), "{qr_dbg}");
}

#[test]
fn capabilities_omit_secret_chats_and_match_sponsored_feature() {
    let caps = engine_capabilities();
    assert_eq!(caps.backend, BackendKind::Grammers);
    assert!(!caps.secret_chats);
    assert!(!caps.tdlib_logging);
    assert_eq!(
        caps.sponsored_messages,
        cfg!(feature = "sponsored-messages")
    );
    assert!(caps.qr_login && caps.email_login && caps.two_factor);
    assert!(caps.proxy_socks5 && caps.proxy_http && caps.proxy_mtproto);
}

#[tokio::test]
async fn login_code_email_2fa_qr_and_encrypted_session_resume() {
    let dir = tempfile::tempdir().unwrap();

    // 1. Phone + Email + 2FA login stores encrypted auth key and resumes unattended.
    let db = EngineDb::memory();
    let transport = Arc::new(FakeTransport::new());
    {
        let mut s = transport.state();
        s.auth_policy.require_email = true;
        s.auth_policy.expected_password = Some("2fa-password".into());
    }
    let store = Arc::new(Store::default());
    let mut client = Client::with_components(
        store.clone(),
        test_params(dir.path(), "keychain-secret-1"),
        db.clone(),
        transport.clone(),
        RequestScheduler::new(),
    );

    let mut auth = ScriptedAuth::phone("+15551234567", "12345");
    client.authorize(&mut auth).await;
    assert!(
        auth.errors.is_empty(),
        "unexpected errors: {:?}",
        auth.errors
    );
    assert!(client.is_authorized());
    assert!(client.is_database_encrypted());
    assert_eq!(store.me(), 1);
    assert!(db.has_encrypted_auth_keys().await.unwrap());

    // Key rotation re-encrypts auth key and allows unattended resume under the new key.
    client
        .set_database_encryption_key("keychain-secret-2".into())
        .await
        .unwrap();

    let store2 = Arc::new(Store::default());
    let mut resumed = Client::with_components(
        store2.clone(),
        test_params(dir.path(), "keychain-secret-2"),
        db.clone(),
        transport.clone(),
        RequestScheduler::new(),
    );
    let mut unattended = Unattended;
    resumed.authorize(&mut unattended).await;
    assert!(resumed.is_authorized());
    assert_eq!(store2.me(), 1);

    // 2. QR login flow with link refresh + 2FA.
    let qr_db = EngineDb::memory();
    let qr_transport = Arc::new(FakeTransport::new());
    {
        let mut s = qr_transport.state();
        s.auth_policy.qr_polls_before_confirm = 1;
        s.auth_policy.expected_password = Some("2fa-password".into());
    }
    let mut qr_client = Client::with_components(
        Arc::new(Store::default()),
        test_params(dir.path(), "qr-key"),
        qr_db,
        qr_transport,
        RequestScheduler::new(),
    );
    let mut qr_auth = ScriptedAuth::qr();
    qr_client.authorize(&mut qr_auth).await;
    assert!(qr_client.is_authorized());
    assert_eq!(qr_auth.qr_links.len(), 2);
}

#[tokio::test]
async fn a_phone_number_is_taken_while_a_qr_code_is_shown() {
    let dir = tempfile::tempdir().unwrap();
    let transport = Arc::new(FakeTransport::new());
    // Nobody ever scans it
    transport.state().auth_policy.qr_polls_before_confirm = u32::MAX;
    let mut client = Client::with_components(
        Arc::new(Store::default()),
        test_params(dir.path(), "key"),
        EngineDb::memory(),
        transport,
        RequestScheduler::new(),
    );
    let phone = |number: &str| Detour::Login(Login::PhoneNumber(number.into()));
    let mut auth = ScriptedAuth::qr();
    auth.code = "12345".into();
    // The last first: a number Telegram refuses leaves the QR code where it is
    auth.detours = vec![phone("+15551234567"), phone(" ")];
    client.authorize(&mut auth).await;
    assert!(client.is_authorized());
    assert_eq!(auth.errors, ["PHONE_NUMBER_INVALID"]);
    assert!(auth.told.iter().all(|details| details.leaves_qr));
}

#[tokio::test]
async fn offline_history_send_queue_recovery_and_full_feature_surface() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::default());
    let db = EngineDb::memory();
    let transport = Arc::new(FakeTransport::new());

    {
        let mut s = transport.state();
        s.chats.insert(
            10,
            ChatRecord {
                id: 10,
                title: "Rustaceans".into(),
                peer: ChatPeerKind::Supergroup {
                    group_id: 10,
                    is_channel: false,
                },
                positions: vec![ChatPosition {
                    list: TdChatList::Main,
                    order: 500,
                    is_pinned: false,
                }],
                ..ChatRecord::default()
            },
        );
        s.messages.insert(
            10,
            vec![
                MessageEntry::plain(1, TdMessageSender::User(2), "welcome to rust", 100),
                MessageEntry::plain(2, TdMessageSender::User(2), "offline readable", 101),
            ],
        );
        s.topics.insert(
            10,
            vec![TopicEntry {
                chat_id: 10,
                topic_id: 1,
                name: "General".into(),
                is_general: true,
                ..TopicEntry::default()
            }],
        );
        s.sticker_sets.push(StickerSetEntry {
            id: 42,
            title: "Ferris".into(),
            size: 1,
            stickers: vec![StickerEntry {
                id: 7,
                file_id: 70,
                emoji: "🦀".into(),
                ..StickerEntry::default()
            }],
        });
        #[cfg(feature = "sponsored-messages")]
        s.sponsored.insert(
            10,
            vec![SponsoredMessage {
                message_id: 9001,
                is_recommended: false,
                can_be_reported: true,
                title: "Official Sponsor".into(),
                body: "Check out this channel".into(),
                button_text: "Open".into(),
                sponsor_url: "https://t.me/sponsor".into(),
                sponsor_info: "Verified".into(),
                additional_info: String::new(),
            }],
        );
    }

    let fast_policy = crate::scheduler::RetryPolicy {
        transient_base_delay: std::time::Duration::ZERO,
        max_retries: 1,
        ..crate::scheduler::RetryPolicy::default()
    };
    let client = Client::with_components(
        store.clone(),
        test_params(dir.path(), "k"),
        db.clone(),
        transport.clone(),
        RequestScheduler::with_clock(Arc::new(crate::scheduler::SystemClock), fast_policy),
    );
    let req = client.requests();

    // Load chats & history online (persists to DB).
    assert!(req.load_chats(TdChatList::Main, 20).await);
    let (batch, _) = req.get_chat_history_batch(10, None, 0, 0, 20).await;
    assert_eq!(batch.len(), 2);

    // Drafts, topics, stickers, privacy, sessions, profiles, notifications, sponsored.
    req.set_draft(10, None, "work in progress").await.unwrap();
    assert_eq!(store.draft(10, None), "work in progress");
    assert_eq!(req.get_forum_topics(10).await.unwrap().len(), 1);
    assert_eq!(req.get_sticker_sets().await.unwrap().len(), 1);
    assert_eq!(req.get_sticker_set(42).await.unwrap().title, "Ferris");

    req.set_privacy_rules(
        PrivacySetting::PhoneNumber,
        &PrivacyRules {
            audience: Audience::Nobody,
            ..PrivacyRules::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(
        req.privacy_settings()
            .await
            .unwrap()
            .rules(PrivacySetting::PhoneNumber)
            .unwrap()
            .audience,
        Audience::Nobody
    );

    req.set_notification_option(
        NotificationTarget::Scope(NotificationScope::Groups),
        NotificationOption::Preview,
        Some(false),
    )
    .await
    .unwrap();
    assert!(
        !req.notification_settings(None)
            .await
            .unwrap()
            .scope(NotificationScope::Groups)
            .unwrap()
            .preview
    );

    assert_eq!(req.active_sessions().await.unwrap().len(), 1);
    req.change_profile(&ProfileChange::Bio("Rust developer".into()))
        .await
        .unwrap();
    req.load_profile(1).await.unwrap();
    assert_eq!(
        store.users_full_info().get(&1).unwrap().bio,
        "Rust developer"
    );

    #[cfg(feature = "sponsored-messages")]
    {
        let sponsored = req.get_chat_sponsored_messages(10).await.unwrap();
        assert_eq!(sponsored.len(), 1);
        req.view_sponsored_message(10, 9001).await;
        req.click_sponsored_message(10, 9001, false).await.unwrap();
        assert_eq!(transport.state().sponsored_views, vec![(10, 9001)]);
        assert_eq!(transport.state().sponsored_clicks, vec![(10, 9001, false)]);
    }

    // Go offline: history & search still work from engine.db, and sends queue as Failed.
    transport.state().offline = true;
    let (offline_batch, _) = req.get_chat_history_batch(10, None, 0, 0, 20).await;
    assert_eq!(offline_batch.len(), 2);
    let offline_hits = req
        .search_chat_messages(10, None, "offline".into(), Default::default(), 10)
        .await
        .unwrap();
    assert_eq!(offline_hits.len(), 1);

    let dest = Destination {
        chat_id: 10,
        ..Destination::default()
    };
    assert!(
        req.send_message(dest, "sent while offline".into())
            .await
            .is_err()
    );
    let pending = req.pending_sends().await.unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].state, SendQueueState::Failed);

    // Reconnect and flush send queue -> delivered & cleared from queue.
    transport.state().offline = false;
    let flushed = req.flush_send_queue().await.unwrap();
    assert_eq!(flushed.len(), 1);
    assert_eq!(flushed[0].message_content_to_string(), "sent while offline");
    assert!(req.pending_sends().await.unwrap().is_empty());

    // Online/typing always sent per API terms §1.4.
    req.online().await;
    req.send_typing(10, None).await;
    assert_eq!(transport.state().online_history, vec![true]);
    assert_eq!(transport.state().typing_calls, vec![(10, None)]);
}

#[tokio::test]
async fn refuses_forwarding_protected_messages() {
    // Regression (Telegram API terms §3.1): forward_messages previously did not reject
    // messages marked can_be_forwarded == false locally before calling transport.
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::default());
    let db = EngineDb::memory();
    let transport = Arc::new(FakeTransport::new());

    let mut protected = MessageEntry::plain(77, TdMessageSender::User(2), "protected post", 200);
    protected.set_can_be_forwarded(false);
    db.upsert_messages(10, None, &[protected.clone()])
        .await
        .unwrap();
    transport.state().messages.insert(10, vec![protected]);

    let client = Client::with_components(
        store,
        test_params(dir.path(), ""),
        db,
        transport,
        RequestScheduler::new(),
    );
    let err = client
        .requests()
        .forward_messages(20, 10, vec![77], Default::default())
        .await
        .unwrap_err();
    assert_eq!(err.code, 400);
    assert_eq!(err.message, "CHAT_FORWARDS_RESTRICTED");
}

#[tokio::test]
async fn forward_messages_returns_failed_count_matching_tdlib_contract() {
    // Regression (#28): tgrs-engine previously returned forwarded_count instead of failed_count,
    // causing tgrs-app::bridge::forward_status to report total failure on every forward.
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::default());
    let db = EngineDb::memory();
    let transport = Arc::new(FakeTransport::new());

    let msg = MessageEntry::plain(88, TdMessageSender::User(2), "forwardable", 200);
    db.upsert_messages(10, None, std::slice::from_ref(&msg))
        .await
        .unwrap();
    transport.state().messages.insert(10, vec![msg]);

    let client = Client::with_components(
        store,
        test_params(dir.path(), ""),
        db,
        transport,
        RequestScheduler::new(),
    );
    let failed = client
        .requests()
        .forward_messages(20, 10, vec![88], Default::default())
        .await
        .unwrap();
    assert_eq!(failed, 0);

    // One existing + one missing message => 1 failed.
    let partial_failed = client
        .requests()
        .forward_messages(20, 10, vec![88, 999], Default::default())
        .await
        .unwrap();
    assert_eq!(partial_failed, 1);
}

/// Message `id`, whose photo is the file `file_id`.
fn photo_message(id: i64, file_id: i32) -> MessageEntry {
    let photo = Media {
        kind: MediaKind::Photo,
        file: MediaFile {
            id: file_id,
            ..MediaFile::default()
        },
        file_name: String::new(),
        mime_type: String::new(),
        duration_secs: 0,
        width: 0,
        height: 0,
        minithumbnail: None,
        preview: None,
        thumbnail: None,
        ..Media::default()
    };
    MessageEntry::with_media(id, TdMessageSender::User(10), photo, 1_700_000_000)
}

#[tokio::test]
async fn the_file_of_a_deleted_message_leaves_the_cache() {
    // Regression: a photo stayed on disk after its sender deleted it.
    let dir = tempfile::tempdir().unwrap();
    let transport = FakeTransport::new();
    transport.state().files.insert(7, vec![1, 2, 3]);
    let client = Client::with_components(
        Arc::new(Store::default()),
        test_params(dir.path(), ""),
        EngineDb::memory(),
        Arc::new(transport),
        RequestScheduler::new(),
    );
    let message = photo_message(5, 7);
    client
        .db()
        .upsert_messages(10, None, &[message])
        .await
        .unwrap();
    let path = client.shared.files.download(7).await.unwrap();
    assert!(std::path::Path::new(&path).exists());

    let update = EngineUpdate::AccountMessagesDeleted {
        message_ids: vec![5],
    };
    client.apply_update(update).await.unwrap();

    assert!(!std::path::Path::new(&path).exists());
    assert_eq!(client.db().load_file(7).await.unwrap(), None);
}

#[tokio::test]
async fn messages_that_expired_while_tgrs_was_closed_are_gone_at_the_start() {
    let dir = tempfile::tempdir().unwrap();
    let db = EngineDb::memory();
    let message = |id| MessageEntry::plain(id, TdMessageSender::User(10), "timed", 1_700_000_000);
    let expired = message(5).with_expires_at(Some(1_700_000_060));
    let chat = ChatRecord {
        id: 10,
        last_message: Some(expired.clone()),
        ..ChatRecord::default()
    };
    db.upsert_chat(&chat, 0).await.unwrap();
    db.upsert_messages(10, None, &[message(4), expired])
        .await
        .unwrap();
    let store = Arc::new(Store::default());
    let client = Client::with_components(
        store.clone(),
        test_params(dir.path(), ""),
        db.clone(),
        Arc::new(FakeTransport::new()),
        RequestScheduler::new(),
    );
    client.hydrate_from_db().await.unwrap();

    let left = db.load_messages(10, None, 0, 9).await.unwrap();
    assert_eq!(left, [message(4)]);
    let last = store.chats().get(&10).unwrap().last_message.clone();
    assert_eq!(last, Some(message(4)));
}

#[tokio::test]
async fn files_from_before_are_known_at_the_start() {
    let dir = tempfile::tempdir().unwrap();
    let db = EngineDb::memory();
    for (file_id, completed) in [(7, true), (8, false)] {
        let record = crate::db::CachedFileRecord {
            file_id,
            chat_id: 10,
            local_path: String::new(),
            size: 18,
            downloaded_size: 9,
            completed,
            last_accessed: 1_700_000_000,
        };
        db.upsert_file(&record).await.unwrap();
    }
    let store = Arc::new(Store::default());
    let mut client = Client::with_components(
        store.clone(),
        test_params(dir.path(), ""),
        db,
        Arc::new(FakeTransport::new()),
        RequestScheduler::new(),
    );
    client.hydrate_from_db().await.unwrap();
    let has_file = |id| {
        store.has_file(&MediaFile {
            id,
            ..MediaFile::default()
        })
    };
    assert!(has_file(7));
    assert!(!has_file(8), "a part of it is no file");
    client.log_out().await;
    assert!(!has_file(7));
}

#[tokio::test]
async fn history_forgets_what_was_deleted_meanwhile() {
    // Regression: messages deleted while tgrs was closed stayed readable without a connection.
    let dir = tempfile::tempdir().unwrap();
    let message = |id| MessageEntry::plain(id, TdMessageSender::User(10), "text", 1_700_000_000);
    let db = EngineDb::memory();
    let stored: Vec<_> = (1..=6).map(message).collect();
    db.upsert_messages(10, None, &stored).await.unwrap();
    let transport = FakeTransport::new();
    let on_server = vec![message(1), message(3), message(5)];
    transport.state().messages.insert(10, on_server);
    let client = Client::with_components(
        Arc::new(Store::default()),
        test_params(dir.path(), ""),
        db.clone(),
        Arc::new(transport.clone()),
        RequestScheduler::new(),
    );
    let requests = client.requests();
    let left = async || {
        let left = db.load_messages(10, None, 0, 9).await.unwrap();
        left.iter().map(MessageEntry::id).collect::<Vec<_>>()
    };

    // A page only tells about the messages it spans
    requests.get_chat_history_batch(10, None, 0, 0, 2).await;
    assert_eq!(left().await, [1, 2, 3, 5], "the page is 3 and 5");
    requests.get_chat_history_batch(10, None, 3, 0, 2).await;
    assert_eq!(left().await, [1, 3, 5]);

    // Without a connection nothing is known to be gone
    transport.state().offline = true;
    let (messages, _) = requests.get_chat_history_batch(10, None, 0, 0, 9).await;
    assert_eq!(messages.len(), 3);
    assert_eq!(left().await, [1, 3, 5]);

    transport.state().offline = false;
    transport.state().messages.clear();
    requests.get_chat_history_batch(10, None, 0, 0, 9).await;
    assert_eq!(left().await, [0i64; 0]);
}

#[tokio::test]
async fn what_older_versions_kept_is_deleted_once() {
    // Regression: self-destructing media that 0.4.0 stored would stay for good.
    let dir = tempfile::tempdir().unwrap();
    let db = EngineDb::memory();
    db.set_meta(SCHEMA_VERSION_KEY, "1").await.unwrap();
    let message = MessageEntry::plain(5, TdMessageSender::User(10), "old", 1_700_000_000);
    let chat = ChatRecord {
        id: 10,
        title: "Alice".into(),
        last_message: Some(message.clone()),
        ..ChatRecord::default()
    };
    db.upsert_chat(&chat, 0).await.unwrap();
    let messages = [message];
    db.upsert_messages(10, None, &messages).await.unwrap();
    let transport = FakeTransport::new();
    transport.state().files.insert(7, vec![1, 2, 3]);
    let store = Arc::new(Store::default());
    let client = Client::with_components(
        store.clone(),
        test_params(dir.path(), ""),
        db.clone(),
        Arc::new(transport),
        RequestScheduler::new(),
    );
    let path = client.shared.files.download(7).await.unwrap();

    client.hydrate_from_db().await.unwrap();
    assert!(!std::path::Path::new(&path).exists());
    assert_eq!(db.load_messages(10, None, 0, 9).await.unwrap(), []);
    let chat = store.chats().get(&10).cloned().unwrap();
    assert_eq!((chat.title.as_str(), chat.last_message), ("Alice", None));

    db.upsert_messages(10, None, &messages).await.unwrap();
    client.hydrate_from_db().await.unwrap();
    let left = db.load_messages(10, None, 0, 9).await.unwrap();
    assert_eq!(left, messages, "only once");
}

fn live_client(dir: &std::path::Path, scheduler: RequestScheduler) -> (Client, FakeTransport) {
    let transport = FakeTransport::new();
    let client = Client::with_components(
        Arc::new(Store::default()),
        test_params(dir, ""),
        EngineDb::memory(),
        Arc::new(transport.clone()),
        scheduler,
    );
    client.shared.store.set_me(1);
    (client, transport)
}

fn chat_of(id: i64, title: &str) -> ChatRecord {
    ChatRecord {
        id,
        title: title.into(),
        peer: ChatPeerKind::Private { user_id: id },
        positions: vec![ChatPosition {
            list: TdChatList::Main,
            order: 1,
            is_pinned: false,
        }],
        ..ChatRecord::default()
    }
}

fn new_message(chat_id: i64, id: i64, timestamp: i64) -> EngineUpdate {
    let sender = TdMessageSender::User(chat_id);
    EngineUpdate::NewMessage {
        chat_id,
        topic: None,
        message: MessageEntry::plain(id, sender, "hi", i32::try_from(timestamp).unwrap()),
        pts: None,
        pts_count: 0,
        silent: false,
        chat_order: None,
    }
}

fn signed_out() -> ClientError {
    ClientError::new(401, "AUTH_KEY_UNREGISTERED")
}

fn alerts(rx: &mut tokio::sync::mpsc::UnboundedReceiver<Notification>) -> Vec<(String, i64)> {
    std::iter::from_fn(|| rx.try_recv().ok())
        .filter_map(|n| match n {
            Notification::NewMessage(alert) => Some((alert.chat_title, alert.message_id)),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn updates_arrive_from_the_sign_in_until_the_client_closes() {
    // Regression: nothing ever asked Telegram for updates, so new, edited and deleted messages
    // showed only after a chat was opened again.
    let dir = tempfile::tempdir().unwrap();
    let (mut client, transport) = live_client(dir.path(), RequestScheduler::new());
    let key = transport.state().valid_auth_key.clone();
    client.db().save_auth_key(2, "", &key, 0).await.unwrap();
    client.authorize(&mut ScriptedAuth::qr()).await;
    assert!(client.is_authorized());
    assert!(client.background.is_some(), "nobody would ever get them");
    client.shared.store.upsert_chat(chat_of(10, "Alice"));

    transport.push_updates(Ok(vec![new_message(10, 5, 1), new_message(10, 6, 1)]));
    transport.wait_for_confirmed(1).await;
    let stored = client.db().load_messages(10, None, 0, 9).await.unwrap();
    assert_eq!(stored.len(), 2);
    assert_eq!(client.shared.store.chat_list()[0].unread_count, 2);

    let deleted = EngineUpdate::AccountMessagesDeleted {
        message_ids: vec![5, 6],
    };
    transport.push_updates(Ok(vec![deleted]));
    transport.wait_for_confirmed(2).await;
    let stored = client.db().load_messages(10, None, 0, 9).await.unwrap();
    assert_eq!(stored, []);

    client.close().await;
    assert_eq!(Arc::strong_count(&client.shared), 1, "nothing runs on");
}

#[tokio::test]
async fn only_news_is_notified() {
    let dir = tempfile::tempdir().unwrap();
    let (mut client, transport) = live_client(dir.path(), RequestScheduler::new());
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    client.start(tx);
    client.shared.store.upsert_chat(chat_of(10, "Alice"));
    // A chat that isn't in the list yet: the list has its message too
    let mut bob = chat_of(20, "Bob");
    bob.last_message = Some(MessageEntry::plain(7, TdMessageSender::User(20), "hi", 1));
    bob.unread_count = 1;
    transport.state().chats.insert(20, bob);

    let now = unix_now();
    transport.push_updates(Ok(vec![
        new_message(10, 5, now - 3600),
        new_message(10, 6, now),
        new_message(20, 7, now),
        new_message(10, 6, now),
    ]));
    transport.push_updates(Err(signed_out()));
    client.shared.follow_updates().await;

    let expected = [("Alice".to_owned(), 6), ("Bob".to_owned(), 7)];
    assert_eq!(alerts(&mut rx), expected);
    let unread = |id| client.shared.store.chats().get(&id).unwrap().unread_count;
    assert_eq!((unread(10), unread(20)), (2, 1));
}

#[derive(Debug, Default)]
struct RecordingClock(Mutex<Vec<Duration>>);

impl crate::scheduler::SchedulerClock for RecordingClock {
    fn now(&self) -> std::time::Instant {
        std::time::Instant::now()
    }

    fn sleep(&self, duration: Duration) -> std::pin::Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        self.0.lock().unwrap().push(duration);
        Box::pin(async {})
    }
}

#[tokio::test]
async fn updates_go_on_after_a_lost_connection() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Arc::new(RecordingClock::default());
    let policy = crate::scheduler::RetryPolicy {
        max_retries: 0,
        ..Default::default()
    };
    let scheduler = RequestScheduler::with_clock(clock.clone(), policy);
    let (client, transport) = live_client(dir.path(), scheduler);
    client.shared.store.upsert_chat(chat_of(10, "Alice"));
    for _ in 0..8 {
        transport.push_updates(Err(ClientError::new(503, "connection reset")));
    }
    transport.push_updates(Ok(vec![new_message(10, 5, 1)]));
    transport.push_updates(Err(ClientError::new(503, "connection reset")));
    transport.push_updates(Err(signed_out()));

    client.shared.follow_updates().await;

    let stored = client.db().load_messages(10, None, 0, 9).await.unwrap();
    assert_eq!(stored.len(), 1);
    assert_eq!(transport.state().confirmed_updates, 1);
    let pauses: Vec<u64> = clock
        .0
        .lock()
        .unwrap()
        .iter()
        .map(Duration::as_secs)
        .collect();
    assert_eq!(pauses, [1, 2, 4, 8, 16, 32, 60, 60, 1]);
}

#[tokio::test]
async fn signing_in_waits_for_a_network() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Arc::new(RecordingClock::default());
    let scheduler = RequestScheduler::with_clock(clock.clone(), Default::default());
    let (mut client, transport) = live_client(dir.path(), scheduler);
    transport.state().offline = true;
    let mut auth = ScriptedAuth {
        patience: 6,
        network: Some(transport.clone()),
        ..ScriptedAuth::phone("+15551234567", "12345")
    };

    client.authorize(&mut auth).await;

    assert!(client.is_authorized());
    assert_eq!(auth.errors, ["NETWORK_OFFLINE"; 6]);
    let paused: Duration = clock.0.lock().unwrap().iter().sum();
    assert_eq!(paused, Duration::from_secs(1 + 2 + 4 + 8 + 8 + 8));
}

#[tokio::test]
async fn who_has_to_sign_in_hears_it_without_a_network() {
    let dir = tempfile::tempdir().unwrap();
    let (mut client, transport) = live_client(dir.path(), RequestScheduler::new());
    transport.state().offline = true;
    let mut auth = ScriptedAuth::phone("+15551234567", "12345");
    client.authorize(&mut auth).await;
    assert!(auth.told.is_empty(), "Telegram wasn't reached");
    assert_eq!(auth.needed.len(), 1);
    assert!(auth.needed[0].leaves_qr);

    // Signed in: nothing has to be done the next time, whether there is a network or not
    transport.state().offline = false;
    client.authorize(&mut auth).await;
    assert!(client.is_authorized());
    transport.state().offline = true;
    let mut next = ScriptedAuth::phone("", "");
    client.authorize(&mut next).await;
    assert!(next.needed.is_empty());
    assert_eq!(next.errors, ["NETWORK_OFFLINE"]);
}

#[tokio::test]
async fn nobody_there_doesnt_wait_for_a_network() {
    let dir = tempfile::tempdir().unwrap();
    let clock = Arc::new(RecordingClock::default());
    let scheduler = RequestScheduler::with_clock(clock.clone(), Default::default());
    let (mut client, transport) = live_client(dir.path(), scheduler);
    transport.state().offline = true;

    client.authorize(&mut Unattended).await;

    assert!(!client.is_authorized());
    assert!(clock.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn edit_message_preserves_media_attachment_and_parses_markdown_caption() {
    let dir = tempfile::tempdir().unwrap();
    let (client, _transport) = live_client(dir.path(), RequestScheduler::new());
    client.shared.store.upsert_chat(chat_of(10, "Alice"));
    client.shared.store.open_chat(10);

    let photo = tgrs_core::model::Media {
        kind: tgrs_core::model::MediaKind::Photo,
        file: tgrs_core::model::MediaFile {
            id: 42,
            local_path: String::new(),
            is_downloaded: false,
            size: 1024,
        },
        file_name: String::new(),
        mime_type: "image/jpeg".into(),
        duration_secs: 0,
        width: 800,
        height: 600,
        minithumbnail: None,
        preview: None,
        thumbnail: None,
        ..tgrs_core::model::Media::default()
    };
    let original = MessageEntry::from_parts(
        77,
        TdMessageSender::User(1),
        vec![
            vec![tgrs_core::model::TextSpan::plain(photo.summary())],
            vec![tgrs_core::model::TextSpan::plain("old caption")],
        ],
        tgrs_core::model::MessageContentType::Media(photo.clone()),
        None,
        None,
        1_700_000_000,
        false,
        false,
        Vec::new(),
        true,
    );
    client
        .shared
        .applier
        .apply(EngineUpdate::NewMessage {
            chat_id: 10,
            topic: None,
            message: original,
            pts: None,
            pts_count: 0,
            silent: false,
            chat_order: None,
        })
        .await
        .unwrap();

    client
        .requests()
        .edit_message(77, "**new** caption".into())
        .await
        .unwrap();

    let edited = client.shared.store.get_message(77).expect("message exists");
    assert!(edited.is_edited());
    assert_eq!(
        edited.content_type(),
        &tgrs_core::model::MessageContentType::Media(photo.clone())
    );
    assert_eq!(edited.media(), Some(&photo));
    let lines = edited.content();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0][0].text, photo.summary());
    assert!(
        lines[1]
            .iter()
            .any(|s| { s.text == "new" && s.style == tgrs_core::model::TextStyle::BOLD })
    );
}

#[tokio::test]
async fn send_message_preserves_reply_quote_and_avoids_local_id_collision_after_hydrate() {
    use tgrs_core::model::{LinkPreviewOptions, TdMessageReplyTo, TextQuote};

    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::default());
    let db = EngineDb::memory();
    let transport = Arc::new(FakeTransport::new());
    let client = Client::with_components(
        store,
        test_params(dir.path(), ""),
        db.clone(),
        transport.clone(),
        RequestScheduler::new(),
    );

    // Pre-seed an existing failed send at local_id = -1 (simulating restart).
    db.enqueue_send(&QueuedSend {
        local_id: -1,
        chat_id: 10,
        topic_id: None,
        reply_to: None,
        reply_quote: None,
        link_preview: Default::default(),
        silent: false,
        text: "earlier failed".into(),
        state: SendQueueState::Failed,
        error: "offline".into(),
        created_at: 1_700_000_000,
        attempts: 1,
    })
    .await
    .unwrap();
    client.hydrate_from_db().await.unwrap();

    // 1. Online send preserves reply_quote through QueuedSend -> dispatch_queued_send.
    let sent = client
        .requests()
        .send_message(
            Destination {
                chat_id: 10,
                reply_to: Some(5),
                reply_quote: Some(TextQuote {
                    text: "quoted snippet".into(),
                    position: 3,
                }),
                link_preview: LinkPreviewOptions {
                    is_disabled: true,
                    show_above_text: true,
                    prefer_small_media: false,
                },
                ..Destination::default()
            },
            "replying".into(),
        )
        .await
        .unwrap();
    match sent.reply_to() {
        Some(TdMessageReplyTo::Message(r)) => {
            assert_eq!(r.quote.as_deref(), Some("quoted snippet"));
        }
        other => panic!("expected reply_to with quote, got {other:?}"),
    }

    // 2. A new failed send must not overwrite the pre-existing local_id = -1 row.
    transport.state().next_send_error = Some(ClientError::new(400, "MESSAGE_TOO_LONG"));
    let _ = client
        .requests()
        .send_message(
            Destination {
                chat_id: 10,
                ..Destination::default()
            },
            "second failed".into(),
        )
        .await;
    let queue = db.load_send_queue().await.unwrap();
    assert_eq!(queue.len(), 2, "must preserve both failed sends: {queue:?}");
}

#[cfg(feature = "sqlite")]
#[tokio::test]
async fn log_out_wipes_all_local_db_tables_cached_files_and_store() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::default());
    let db = EngineDb::open_sqlite(dir.path().join("engine.db")).unwrap();
    let transport = Arc::new(FakeTransport::new());
    let mut client = Client::with_components(
        store.clone(),
        test_params(dir.path(), "secret-key"),
        db.clone(),
        transport.clone(),
        RequestScheduler::new(),
    );

    // Seed auth key, user, chat, message, send_queue, cached file on disk, and Store.
    db.save_auth_key(2, "secret-key", &[0x55; 256], 1_700_000_000)
        .await
        .unwrap();
    db.save_me_id(42).await.unwrap();
    let user = tgrs_core::model::UserRecord {
        id: 42,
        first_name: "Alice".into(),
        ..Default::default()
    };
    db.upsert_user(&user, 1_700_000_000).await.unwrap();
    let chat = ChatRecord {
        id: 10,
        title: "Private".into(),
        peer: ChatPeerKind::Private { user_id: 42 },
        ..Default::default()
    };
    db.upsert_chat(&chat, 1_700_000_000).await.unwrap();
    db.upsert_messages(
        10,
        None,
        &[MessageEntry::plain(
            1,
            TdMessageSender::User(42),
            "confidential",
            1_700_000_000,
        )],
    )
    .await
    .unwrap();
    db.enqueue_send(&QueuedSend {
        local_id: -1,
        chat_id: 10,
        topic_id: None,
        reply_to: None,
        reply_quote: None,
        link_preview: Default::default(),
        silent: false,
        text: "pending secret".into(),
        state: SendQueueState::Pending,
        error: String::new(),
        created_at: 1_700_000_000,
        attempts: 0,
    })
    .await
    .unwrap();
    let cached_file = dir.path().join("files/file_7.bin");
    std::fs::create_dir_all(cached_file.parent().unwrap()).unwrap();
    std::fs::write(&cached_file, b"cached photo bytes").unwrap();
    db.upsert_file(&crate::db::CachedFileRecord {
        file_id: 7,
        chat_id: 10,
        local_path: cached_file.to_string_lossy().into_owned(),
        size: 18,
        downloaded_size: 18,
        completed: true,
        last_accessed: 1_700_000_000,
    })
    .await
    .unwrap();
    client.hydrate_from_db().await.unwrap();
    assert_eq!(store.me(), 42);
    assert!(!store.chats().is_empty());

    client.log_out().await;

    assert!(db.list_auth_key_dcs().await.unwrap().is_empty());
    assert!(db.load_chats().await.unwrap().is_empty());
    assert!(db.load_users().await.unwrap().is_empty());
    assert!(db.load_messages(10, None, 0, 10).await.unwrap().is_empty());
    assert!(db.load_send_queue().await.unwrap().is_empty());
    assert!(db.load_all_files().await.unwrap().is_empty());
    assert_eq!(db.load_me_id().await.unwrap(), 0);
    assert!(!cached_file.exists(), "cached media file must be deleted");
    assert_eq!(store.me(), 0);
    assert!(store.chats().is_empty());
    assert!(store.users().is_empty());
}

#[tokio::test]
async fn the_shared_media_of_a_chat_are_counted_by_their_kind() {
    let dir = tempfile::tempdir().unwrap();
    let transport = FakeTransport::new();
    let text = MessageEntry::plain(1, TdMessageSender::User(10), "hello", 1_700_000_000);
    let messages = vec![photo_message(3, 8), photo_message(2, 7), text];
    transport.state().messages.insert(10, messages);
    let client = Client::with_components(
        Arc::new(Store::default()),
        test_params(dir.path(), ""),
        EngineDb::memory(),
        Arc::new(transport),
        RequestScheduler::new(),
    );
    let counts = client
        .requests()
        .count_shared_media(10, None)
        .await
        .unwrap();
    let there: Vec<_> = counts.iter().filter(|(_, count)| *count > 0).collect();
    assert_eq!(counts.len(), SharedMediaFilter::ALL.len());
    assert_eq!(there, [&(SharedMediaFilter::Photos, 2)]);
}

/// Regression: a chat that was pinned here stayed where it was, as did those whose order was
/// changed here, and after a start the chats of the last time were over all others.
#[tokio::test]
async fn a_chat_that_is_pinned_goes_to_the_top() {
    let dir = tempfile::tempdir().unwrap();
    let (client, transport) = live_client(dir.path(), RequestScheduler::new());
    let sent = |id: i64, timestamp: i32| {
        let sender = TdMessageSender::User(id);
        MessageEntry::plain(i64::from(timestamp), sender, "hi", timestamp)
    };
    for id in 10..14 {
        let mut chat = chat_of(id, "");
        let newest = 1_700_000_000 - id as i32;
        // As the versions up to 0.5.0 saved them: with seconds, or with more for a new message
        chat.positions[0].order = i64::from(newest) << (32 * (id % 2));
        chat.last_message = Some(sent(id, newest));
        client.shared.db.upsert_chat(&chat, 0).await.unwrap();
        transport.state().chats.insert(id, chat);
    }
    client.hydrate_from_db().await.unwrap();
    let store = &client.shared.store;
    let listed = || {
        let chats = store.chat_list().into_iter();
        chats.map(|chat| chat.chat_id).collect::<Vec<_>>()
    };
    assert_eq!(listed(), [10, 11, 12, 13]);

    let requests = client.requests();
    requests.set_chat_pinned(12, true).await.unwrap();
    requests.set_chat_pinned(13, true).await.unwrap();
    assert_eq!(listed(), [13, 12, 10, 11]);
    requests
        .set_pinned_chats(false, vec![12, 13])
        .await
        .unwrap();
    assert_eq!(listed(), [12, 13, 10, 11]);
    requests.set_chat_pinned(12, false).await.unwrap();
    assert_eq!(listed(), [13, 10, 11, 12]);
    requests.set_chat_archived(13, true).await.unwrap();
    assert_eq!(listed(), [10, 11, 12]);
    requests.set_chat_archived(13, false).await.unwrap();
    assert_eq!(listed(), [10, 11, 12, 13]);
}
