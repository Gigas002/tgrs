//! Shared storage test suite executed against EVERY compiled backend
//! (`memory`, `sqlite`, and `turso` when enabled).

#[cfg(any(feature = "sqlite", feature = "turso"))]
use std::path::PathBuf;

use tgrs_core::model::{
    ChatPeerKind, ChatPosition, ChatRecord, Media, MediaKind, MessageEntry, TdChatList,
    TdMessageSender, TopicEntry, UserKind, UserRecord, UserStatusKind,
};

use super::*;

async fn run_shared_storage_suite(db: EngineDb) {
    // 1. Meta & update state
    assert_eq!(db.load_me_id().await.unwrap(), 0);
    db.save_me_id(42).await.unwrap();
    assert_eq!(db.load_me_id().await.unwrap(), 42);

    let state = UpdateState {
        pts: 100,
        qts: 7,
        date: 1_700_000_000,
        seq: 3,
    };
    db.save_update_state(state).await.unwrap();
    assert_eq!(db.load_update_state().await.unwrap(), state);

    assert_eq!(db.load_stream_state().await.unwrap(), None);
    let stream = StreamState {
        pts: 5,
        channels: vec![ChannelStreamState {
            id: 7,
            pts: 9,
            access_hash: Some(-3),
        }],
        ..StreamState::default()
    };
    db.save_stream_state(&stream).await.unwrap();
    assert_eq!(db.load_stream_state().await.unwrap(), Some(stream));

    // 2. Encrypted auth keys + rotation + logout wipe
    let key_bytes = vec![0x5Au8; 256];
    db.save_auth_key(2, "keychain-v1", &key_bytes, 1_700_000_001)
        .await
        .unwrap();
    assert!(db.has_encrypted_auth_keys().await.unwrap());
    assert_eq!(db.list_auth_key_dcs().await.unwrap(), vec![2]);
    assert_eq!(
        db.load_auth_key(2, "keychain-v1")
            .await
            .unwrap()
            .unwrap()
            .as_slice(),
        key_bytes.as_slice()
    );
    assert!(db.load_auth_key(2, "wrong").await.is_err());

    let rotated = db
        .rotate_auth_keys("keychain-v1", "keychain-v2", 1_700_000_002)
        .await
        .unwrap();
    assert_eq!(rotated, 1);
    assert_eq!(
        db.load_auth_key(2, "keychain-v2")
            .await
            .unwrap()
            .unwrap()
            .as_slice(),
        key_bytes.as_slice()
    );
    assert!(db.load_auth_key(2, "keychain-v1").await.is_err());

    // 3. Users, chats, topics
    let alice = UserRecord {
        id: 101,
        first_name: "Alice".into(),
        last_name: "Smith".into(),
        active_usernames: vec!["alice".into()],
        editable_username: String::new(),
        phone_number: String::new(),
        status: UserStatusKind::Online {
            expires: 1_700_000_999,
        },
        kind: UserKind::Regular,
        photo: None,
    };
    db.upsert_user(&alice, 1_700_000_010).await.unwrap();
    assert_eq!(db.load_users().await.unwrap(), vec![alice]);

    let chat = ChatRecord {
        id: 101,
        title: "Alice Smith".into(),
        peer: ChatPeerKind::Private { user_id: 101 },
        positions: vec![ChatPosition {
            list: TdChatList::Main,
            order: 9_000,
            is_pinned: true,
        }],
        unread_count: 2,
        draft: "hello draft".into(),
        ..ChatRecord::default()
    };
    db.upsert_chat(&chat, 1_700_000_010).await.unwrap();
    let chats = db.load_chats().await.unwrap();
    assert_eq!(chats.len(), 1);
    assert_eq!(chats[0].title, "Alice Smith");
    assert_eq!(chats[0].draft, "hello draft");
    assert_eq!(chats[0].unread_count, 2);

    let topic = TopicEntry {
        chat_id: 200,
        topic_id: 5,
        name: "Rust".into(),
        order: 50,
        is_pinned: true,
        ..TopicEntry::default()
    };
    db.upsert_topic(&topic).await.unwrap();
    assert_eq!(db.load_topics(200).await.unwrap(), vec![topic]);

    // 4. Messages pagination + offline search + history gaps
    let msgs = vec![
        MessageEntry::plain(10, TdMessageSender::User(101), "first hello", 1000),
        MessageEntry::plain(20, TdMessageSender::User(42), "second rust", 1010),
        MessageEntry::plain(30, TdMessageSender::User(101), "third message", 1020),
    ];
    db.upsert_messages(101, None, &msgs).await.unwrap();
    let latest_two = db.load_messages(101, None, 0, 2).await.unwrap();
    assert_eq!(
        latest_two.iter().map(MessageEntry::id).collect::<Vec<_>>(),
        vec![20, 30]
    );
    let older = db.load_messages(101, None, 20, 10).await.unwrap();
    assert_eq!(
        older.iter().map(MessageEntry::id).collect::<Vec<_>>(),
        vec![10]
    );

    let hits = db.search_messages(Some(101), "RUST", 10).await.unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].1.id(), 20);

    let gap = HistoryGap {
        chat_id: 101,
        topic_id: 0,
        min_id: 30,
        max_id: 90,
    };
    db.record_history_gap(gap).await.unwrap();
    assert_eq!(db.load_history_gaps(101, None).await.unwrap(), vec![gap]);
    db.resolve_history_gap(gap).await.unwrap();
    assert!(db.load_history_gaps(101, None).await.unwrap().is_empty());

    // 5. Persistent send queue (Pending -> Sending -> Failed -> Removed)
    let queued = QueuedSend {
        local_id: -1,
        chat_id: 101,
        topic_id: None,
        reply_to: Some(30),
        reply_quote: None,
        link_preview: Default::default(),
        silent: false,
        text: "offline send".into(),
        state: SendQueueState::Pending,
        error: String::new(),
        created_at: 1_700_000_050,
        attempts: 0,
    };
    db.enqueue_send(&queued).await.unwrap();
    db.update_send_state(-1, SendQueueState::Failed, "network down", 2)
        .await
        .unwrap();
    let q = db.load_send_queue().await.unwrap();
    assert_eq!(q.len(), 1);
    assert_eq!(q[0].state, SendQueueState::Failed);
    assert_eq!(q[0].error, "network down");
    assert_eq!(q[0].attempts, 2);
    db.remove_send(-1).await.unwrap();
    assert!(db.load_send_queue().await.unwrap().is_empty());

    // 6. Files metadata
    let file = CachedFileRecord {
        file_id: 77,
        chat_id: 101,
        local_path: "/tmp/file_77.bin".into(),
        size: 1024,
        downloaded_size: 512,
        completed: false,
        last_accessed: 1_700_000_100,
    };
    db.upsert_file(&file).await.unwrap();
    assert_eq!(db.load_file(77).await.unwrap(), Some(file.clone()));
    let cleared = db.clear_files_for_chat(Some(101)).await.unwrap();
    assert_eq!(cleared, vec![file]);
    assert!(db.load_file(77).await.unwrap().is_none());

    db.upsert_messages(
        101,
        Some(5),
        &[MessageEntry::plain(
            25,
            TdMessageSender::User(101),
            "topic",
            1015,
        )],
    )
    .await
    .unwrap();
    let in_range = db.message_ids(101, None, 20..=30).await.unwrap();
    assert_eq!(in_range, [20, 25, 30]);
    let backwards = std::ops::RangeInclusive::new(30, 20);
    let in_topic = db.message_ids(101, Some(5), 0..=99).await.unwrap();
    assert_eq!(in_topic, [25]);
    assert_eq!(db.message_ids(101, None, backwards).await.unwrap(), [0; 0]);
    db.delete_messages(101, &[25]).await.unwrap();

    // 7. Messages with an auto-delete timer
    let timed = MessageEntry::plain(40, TdMessageSender::User(101), "timed", 1030)
        .with_expires_at(Some(2000));
    db.upsert_messages(101, None, std::slice::from_ref(&timed))
        .await
        .unwrap();
    assert_eq!(db.load_messages_by_id(101, &[40]).await.unwrap(), [timed]);
    assert_eq!(db.expired_messages(1999).await.unwrap(), []);
    assert_eq!(db.expired_messages(2000).await.unwrap(), [(101, 40)]);
    db.delete_messages(101, &[40]).await.unwrap();
    assert_eq!(db.expired_messages(2000).await.unwrap(), []);
    let voice = Media {
        kind: MediaKind::Voice,
        ..Media::default()
    };
    let voice = MessageEntry::with_media(41, TdMessageSender::User(101), voice, 1030);
    let voices = [voice.clone().with_unheard(true)];
    db.upsert_messages(101, None, &voices).await.unwrap();
    assert_eq!(db.load_messages_by_id(101, &[41]).await.unwrap(), voices);
    db.delete_messages(101, &[41]).await.unwrap();

    // 8. Delete messages & chat & auth keys
    let channel_id = MAX_CHANNEL_CHAT_ID - 5;
    db.upsert_messages(channel_id, None, &msgs[1..2])
        .await
        .unwrap();
    assert_eq!(
        db.find_account_messages(&[20, 30, 99]).await.unwrap(),
        vec![(101, 20), (101, 30)],
        "a channel's messages have ids of their own"
    );
    let by_id = db.load_messages_by_id(101, &[99, 20]).await.unwrap();
    assert_eq!(by_id, msgs[1..2]);
    db.delete_messages(101, &[20]).await.unwrap();
    assert_eq!(
        db.load_messages(101, None, 0, 10)
            .await
            .unwrap()
            .iter()
            .map(MessageEntry::id)
            .collect::<Vec<_>>(),
        vec![10, 30]
    );
    // Regression: an edited message of a topic was in none from then on
    let in_topic = |topic| {
        let db = &db;
        async move { db.load_messages(200, Some(topic), 0, 10).await.unwrap() }
    };
    db.upsert_messages(200, Some(5), &msgs[..2]).await.unwrap();
    let edited = MessageEntry::plain(20, TdMessageSender::User(42), "second, edited", 1010);
    db.upsert_messages(200, None, &[edited.clone(), msgs[2].clone()])
        .await
        .unwrap();
    assert_eq!(in_topic(5).await, [msgs[0].clone(), edited.clone()]);
    db.upsert_messages(200, Some(6), std::slice::from_ref(&edited))
        .await
        .unwrap();
    assert_eq!(in_topic(5).await, msgs[..1]);
    assert_eq!(in_topic(6).await, [edited]);
    db.delete_chat(200).await.unwrap();

    db.delete_chat(101).await.unwrap();
    assert!(db.load_chats().await.unwrap().is_empty());
    assert!(db.load_messages(101, None, 0, 10).await.unwrap().is_empty());

    db.delete_all_auth_keys().await.unwrap();
    assert!(db.list_auth_key_dcs().await.unwrap().is_empty());
}

#[tokio::test]
async fn shared_storage_suite_memory() {
    run_shared_storage_suite(EngineDb::memory()).await;
}

#[cfg(feature = "sqlite")]
#[tokio::test]
async fn shared_storage_suite_sqlite_file_persists_across_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(ENGINE_DB_FILENAME);

    let db = EngineDb::open_sqlite(&path).unwrap();
    assert_eq!(db.kind(), StorageBackendKind::Sqlite);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
    run_shared_storage_suite(db.clone()).await;

    // Verify persistence across cold reopen.
    db.save_me_id(999).await.unwrap();
    db.save_auth_key(4, "reopen-key", b"secret-dc4-key", 1_700_000_200)
        .await
        .unwrap();
    drop(db);

    let reopened = EngineDb::open_sqlite(&path).unwrap();
    assert_eq!(reopened.load_me_id().await.unwrap(), 999);
    assert_eq!(
        reopened
            .load_auth_key(4, "reopen-key")
            .await
            .unwrap()
            .unwrap()
            .as_slice(),
        b"secret-dc4-key"
    );
}

#[cfg(feature = "turso")]
#[tokio::test]
async fn shared_storage_suite_turso_file_persists_across_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("turso_engine.db");

    let db = EngineDb::open_turso(&path).await.unwrap();
    assert_eq!(db.kind(), StorageBackendKind::Turso);
    run_shared_storage_suite(db.clone()).await;

    db.save_me_id(888).await.unwrap();
    db.save_auth_key(2, "turso-key", b"secret-turso-key", 1_700_000_300)
        .await
        .unwrap();
    drop(db);

    let reopened = EngineDb::open_turso(&path).await.unwrap();
    assert_eq!(reopened.load_me_id().await.unwrap(), 888);
    assert_eq!(
        reopened
            .load_auth_key(2, "turso-key")
            .await
            .unwrap()
            .unwrap()
            .as_slice(),
        b"secret-turso-key"
    );
}

#[cfg(any(feature = "sqlite", feature = "turso"))]
async fn assert_encrypted_payloads_never_leak_plaintext(db: EngineDb, db_path: &Path) {
    let secret_user = "SECRET_ALICE_HANDLE_9821";
    let secret_chat = "SECRET_CHAT_TITLE_7731";
    let secret_draft = "SECRET_DRAFT_BODY_4412";
    let secret_topic = "SECRET_TOPIC_NAME_5519";
    let secret_msg = "SECRET_MESSAGE_PAYLOAD_6620";
    let secret_queue = "SECRET_QUEUED_SEND_3318";
    let secret_err = "SECRET_SEND_ERROR_1194";

    db.set_encryption_key("master-key-v1");

    db.upsert_user(
        &UserRecord {
            id: 501,
            first_name: secret_user.into(),
            last_name: String::new(),
            active_usernames: vec![secret_user.to_lowercase()],
            editable_username: String::new(),
            phone_number: "+15551234567".into(),
            status: UserStatusKind::Empty,
            kind: UserKind::Regular,
            photo: None,
        },
        1_700_000_000,
    )
    .await
    .unwrap();
    db.upsert_chat(
        &ChatRecord {
            id: 501,
            title: secret_chat.into(),
            peer: ChatPeerKind::Private { user_id: 501 },
            draft: secret_draft.into(),
            ..ChatRecord::default()
        },
        1_700_000_000,
    )
    .await
    .unwrap();
    db.upsert_topic(&TopicEntry {
        chat_id: 600,
        topic_id: 9,
        name: secret_topic.into(),
        ..TopicEntry::default()
    })
    .await
    .unwrap();
    db.upsert_messages(
        501,
        None,
        &[MessageEntry::plain(
            1,
            TdMessageSender::User(501),
            secret_msg,
            1_700_000_010,
        )],
    )
    .await
    .unwrap();
    db.enqueue_send(&QueuedSend {
        local_id: -7,
        chat_id: 501,
        topic_id: None,
        reply_to: None,
        reply_quote: None,
        link_preview: Default::default(),
        silent: false,
        text: secret_queue.into(),
        state: SendQueueState::Failed,
        error: secret_err.into(),
        created_at: 1_700_000_020,
        attempts: 1,
    })
    .await
    .unwrap();

    // Offline search decrypts in Rust and matches case-insensitively.
    let hits = db
        .search_messages(Some(501), "payload_6620", 10)
        .await
        .unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].1.message_content_to_string(), secret_msg);
    let global_hits = db.search_messages(None, "payload_6620", 10).await.unwrap();
    assert_eq!(global_hits.len(), 1);

    // Wrong key & empty key must fail AEAD authentication.
    db.set_encryption_key("wrong-key");
    assert!(matches!(db.load_chats().await, Err(DbError::Crypto(_))));
    assert!(matches!(db.load_users().await, Err(DbError::Crypto(_))));
    assert!(matches!(db.load_topics(600).await, Err(DbError::Crypto(_))));
    assert!(matches!(
        db.load_messages(501, None, 0, 10).await,
        Err(DbError::Crypto(_))
    ));
    assert!(matches!(
        db.load_send_queue().await,
        Err(DbError::Crypto(_))
    ));
    db.set_encryption_key("");
    assert!(matches!(
        db.load_messages(501, None, 0, 10).await,
        Err(DbError::Crypto(_))
    ));

    // Rotate key v1 -> v2 across all 5 tables.
    let rotated = db
        .rotate_record_encryption("master-key-v1", "master-key-v2")
        .await
        .unwrap();
    assert_eq!(rotated, 5);
    assert_eq!(db.load_chats().await.unwrap()[0].title, secret_chat);
    assert_eq!(db.load_users().await.unwrap()[0].first_name, secret_user);
    assert_eq!(db.load_topics(600).await.unwrap()[0].name, secret_topic);
    assert_eq!(
        db.load_messages(501, None, 0, 10).await.unwrap()[0].message_content_to_string(),
        secret_msg
    );
    let sends = db.load_send_queue().await.unwrap();
    assert_eq!(sends[0].text, secret_queue);
    assert_eq!(sends[0].error, secret_err);

    // Old key no longer decrypts after rotation.
    db.set_encryption_key("master-key-v1");
    assert!(matches!(
        db.load_messages(501, None, 0, 10).await,
        Err(DbError::Crypto(_))
    ));

    // Raw bytes on disk (including WAL/SHM if present) must contain ZERO plaintext secrets.
    for suffix in ["", "-wal", "-shm"] {
        let candidate = PathBuf::from(format!("{}{suffix}", db_path.display()));
        let Ok(raw) = std::fs::read(&candidate) else {
            continue;
        };
        for needle in [
            secret_user,
            secret_chat,
            secret_draft,
            secret_topic,
            secret_msg,
            secret_queue,
            secret_err,
        ] {
            assert!(
                !raw.windows(needle.len()).any(|w| w == needle.as_bytes()),
                "plaintext secret {needle:?} leaked in {}",
                candidate.display()
            );
        }
    }
}

#[cfg(feature = "sqlite")]
#[tokio::test]
async fn sqlite_encrypted_records_hide_plaintext_on_disk_and_rotate() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(ENGINE_DB_FILENAME);
    let db = EngineDb::open_sqlite(&path).unwrap();
    assert_encrypted_payloads_never_leak_plaintext(db, &path).await;
}

#[cfg(feature = "turso")]
#[tokio::test]
async fn turso_encrypted_records_hide_plaintext_on_disk_and_rotate() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("turso_encrypted.db");
    let db = EngineDb::open_turso(&path).await.unwrap();
    assert_encrypted_payloads_never_leak_plaintext(db, &path).await;
}

#[cfg(feature = "sqlite")]
#[tokio::test]
async fn legacy_v2_plaintext_db_migrates_to_encrypted_v3_on_hydrate() {
    use crate::client::Client;
    use crate::scheduler::RequestScheduler;
    use crate::transport::fake::FakeTransport;
    use std::sync::Arc;
    use tgrs_core::client::{BackendKind, ClientParams};
    use tgrs_core::store::Store;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(ENGINE_DB_FILENAME);
    let secret = "LEGACY_V2_PLAINTEXT_SECRET_8821";

    // Create a legacy v2 plaintext database (empty key).
    let legacy = EngineDb::open_sqlite(&path).unwrap();
    legacy.set_meta(SCHEMA_VERSION_KEY, "2").await.unwrap();
    legacy
        .upsert_messages(
            10,
            None,
            &[MessageEntry::plain(
                5,
                TdMessageSender::User(2),
                secret,
                1_700_000_000,
            )],
        )
        .await
        .unwrap();
    drop(legacy);

    // Reopen via Client with an encryption key and hydrate -> migrates v2 -> v3 and seals rows.
    let db = EngineDb::open_sqlite(&path).unwrap();
    let params = ClientParams {
        backend: BackendKind::Grammers,
        api_id: 1,
        api_hash: "h".into(),
        database_dir: dir.path().to_path_buf(),
        database_encryption_key: "keychain-migration-secret".into(),
        use_file_database: true,
        use_chat_info_database: true,
        use_message_database: true,
        use_test_dc: true,
        system_language_code: "en".into(),
        device_model: "Linux".into(),
        system_version: "Linux".into(),
        application_version: "0.4.0".into(),
        proxy: None,
    };
    let client = Client::with_components(
        Arc::new(Store::default()),
        params,
        db.clone(),
        Arc::new(FakeTransport::new()),
        RequestScheduler::new(),
    );
    client.hydrate_from_db().await.unwrap();

    assert_eq!(
        db.get_meta(SCHEMA_VERSION_KEY).await.unwrap().as_deref(),
        Some("3")
    );
    let msgs = db.load_messages(10, None, 0, 10).await.unwrap();
    assert_eq!(msgs[0].message_content_to_string(), secret);
    drop(client);
    drop(db);

    for suffix in ["", "-wal", "-shm"] {
        let candidate = PathBuf::from(format!("{}{suffix}", path.display()));
        let Ok(raw) = std::fs::read(&candidate) else {
            continue;
        };
        assert!(
            !raw.windows(secret.len()).any(|w| w == secret.as_bytes()),
            "legacy plaintext leaked in {} after v2->v3 migration",
            candidate.display()
        );
    }
}

#[cfg(all(feature = "sqlite", feature = "turso"))]
#[tokio::test]
#[ignore = "performance benchmark; run with cargo test -p tgrs-engine --release --all-features -- --ignored --nocapture"]
async fn bench_sqlite_vs_turso_storage() {
    use std::time::Instant;

    async fn bench_one(label: &str, db: EngineDb) {
        let msgs: Vec<MessageEntry> = (1..=1000i64)
            .map(|id| {
                MessageEntry::plain(
                    id,
                    TdMessageSender::User(101),
                    &format!(
                        "message payload number {id} with realistic length for storage benchmark"
                    ),
                    1_700_000_000 + id as i32,
                )
            })
            .collect();

        let t0 = Instant::now();
        db.upsert_messages(101, None, &msgs).await.unwrap();
        let insert_ms = t0.elapsed().as_secs_f64() * 1000.0;

        let t1 = Instant::now();
        let mut before = 0i64;
        let mut total_read = 0usize;
        for _ in 0..20 {
            let page = db.load_messages(101, None, before, 50).await.unwrap();
            total_read += page.len();
            if let Some(first) = page.first() {
                before = first.id();
            }
        }
        assert_eq!(total_read, 1000);
        let read_ms = t1.elapsed().as_secs_f64() * 1000.0;

        let t2 = Instant::now();
        for cid in 1..=200i64 {
            let chat = ChatRecord {
                id: cid,
                title: format!("Chat {cid}"),
                peer: ChatPeerKind::Private { user_id: cid },
                positions: vec![ChatPosition {
                    list: TdChatList::Main,
                    order: cid * 100,
                    is_pinned: cid <= 5,
                }],
                unread_count: (cid % 7) as i32,
                ..ChatRecord::default()
            };
            db.upsert_chat(&chat, 1_700_000_000).await.unwrap();
        }
        let loaded = db.load_chats().await.unwrap();
        assert_eq!(loaded.len(), 200);
        let chats_ms = t2.elapsed().as_secs_f64() * 1000.0;

        println!(
            "BENCH {label}: insert_1000_msgs={insert_ms:.2}ms  read_20x50_pages={read_ms:.2}ms  upsert_load_200_chats={chats_ms:.2}ms"
        );
    }

    let dir = tempfile::tempdir().unwrap();
    let sqlite = EngineDb::open_sqlite(dir.path().join("bench_sqlite.db")).unwrap();
    bench_one("sqlite(rusqlite)", sqlite).await;

    let turso = EngineDb::open_turso(dir.path().join("bench_turso.db"))
        .await
        .unwrap();
    bench_one("turso(0.8.4)", turso).await;
}

#[cfg(feature = "sqlite")]
#[tokio::test]
async fn sqlite_preserves_contact_and_reply_markup_across_round_trip() {
    use tgrs_core::model::{InlineButton, InlineButtonAction, MessageContact, ReplyMarkup};

    let db = EngineDb::open_sqlite_in_memory().unwrap();
    let contact = MessageContact {
        phone_number: "+15550199".into(),
        first_name: "Ada".into(),
        last_name: "Lovelace".into(),
        user_id: 42,
    };
    let markup = ReplyMarkup::InlineKeyboard(vec![vec![
        InlineButton {
            text: "Confirm".into(),
            action: InlineButtonAction::Callback(b"ok:1".to_vec()),
        },
        InlineButton {
            text: "Docs".into(),
            action: InlineButtonAction::Url("https://example.org".into()),
        },
    ]]);
    let msg = MessageEntry::plain(9, TdMessageSender::User(1), "hi", 1_700_000_000)
        .with_contact(Some(contact.clone()))
        .with_reply_markup(Some(markup.clone()));
    db.upsert_messages(10, None, &[msg]).await.unwrap();
    let loaded = db.load_messages(10, None, 0, 10).await.unwrap();
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].contact(), Some(&contact));
    assert_eq!(loaded[0].reply_markup(), Some(&markup));
}

#[cfg(feature = "sqlite")]
#[tokio::test]
async fn delete_chat_and_clear_chat_messages_remove_orphan_expiry_and_send_queue_rows() {
    let db = EngineDb::open_sqlite_in_memory().unwrap();
    let expiring = MessageEntry::plain(1, TdMessageSender::User(2), "secret", 1_700_000_000)
        .with_expires_at(Some(1_700_000_060));
    db.upsert_messages(10, None, &[expiring]).await.unwrap();
    assert_eq!(
        db.expired_messages(1_700_000_100).await.unwrap(),
        vec![(10, 1)]
    );
    db.clear_chat_messages(10).await.unwrap();
    assert!(
        db.expired_messages(1_700_000_100).await.unwrap().is_empty(),
        "clear_chat_messages must remove message_expiry rows"
    );

    let expiring2 = MessageEntry::plain(2, TdMessageSender::User(2), "secret2", 1_700_000_000)
        .with_expires_at(Some(1_700_000_060));
    db.upsert_messages(20, None, &[expiring2]).await.unwrap();
    db.enqueue_send(&QueuedSend {
        local_id: -1,
        chat_id: 20,
        topic_id: None,
        reply_to: None,
        reply_quote: None,
        link_preview: Default::default(),
        silent: false,
        text: "queued".into(),
        state: SendQueueState::Pending,
        error: String::new(),
        created_at: 1_700_000_000,
        attempts: 0,
    })
    .await
    .unwrap();
    db.delete_chat(20).await.unwrap();
    assert!(
        db.expired_messages(1_700_000_100).await.unwrap().is_empty(),
        "delete_chat must remove message_expiry rows"
    );
    assert!(
        db.load_send_queue().await.unwrap().is_empty(),
        "delete_chat must remove queued sends for the deleted chat"
    );
}

#[tokio::test]
async fn search_messages_limit_zero_returns_empty() {
    let mem = EngineDb::memory();
    mem.upsert_messages(
        1,
        None,
        &[MessageEntry::plain(
            1,
            TdMessageSender::User(2),
            "hello world",
            1_700_000_000,
        )],
    )
    .await
    .unwrap();
    assert!(
        mem.search_messages(Some(1), "hello", 0)
            .await
            .unwrap()
            .is_empty()
    );

    #[cfg(feature = "sqlite")]
    {
        let sq = EngineDb::open_sqlite_in_memory().unwrap();
        sq.upsert_messages(
            1,
            None,
            &[MessageEntry::plain(
                1,
                TdMessageSender::User(2),
                "hello world",
                1_700_000_000,
            )],
        )
        .await
        .unwrap();
        assert!(
            sq.search_messages(Some(1), "hello", 0)
                .await
                .unwrap()
                .is_empty()
        );
    }
}

/// What is stored in the database of an older version still opens.
#[cfg(any(feature = "sqlite", feature = "turso"))]
#[test]
fn media_stored_without_its_sound_has_none() {
    use super::codec::StoredMedia;
    use tgrs_core::model::{Media, Sound};

    let song = Media {
        sound: Sound::song("Performer", "Title").known(),
        ..Media::default()
    };
    let mut stored = serde_json::to_value(StoredMedia::from(&song)).unwrap();
    let read = |stored| Media::from(serde_json::from_value::<StoredMedia>(stored).unwrap());
    assert_eq!(read(stored.clone()), song);
    stored.as_object_mut().unwrap().remove("sound");
    assert_eq!(read(stored), Media::default());
}
