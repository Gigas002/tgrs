use super::*;

fn realistic_transcript_with_offline_gap() -> Vec<RecordedEvent> {
    vec![
        RecordedEvent::SetMe { user_id: 1 },
        // Pinned main chat (TDLib assigns pinned chats orders near i64::MAX)
        RecordedEvent::Chat {
            chat_id: 100,
            title: "Alice Private".into(),
            is_channel: false,
            is_group: false,
            is_muted: false,
            archived: false,
            order: i64::MAX - 1,
            is_pinned: true,
        },
        // Unpinned main group
        RecordedEvent::Chat {
            chat_id: 200,
            title: "Rust Core Team".into(),
            is_channel: false,
            is_group: true,
            is_muted: false,
            archived: false,
            order: 1_000,
            is_pinned: false,
        },
        // Muted broadcast channel
        RecordedEvent::Chat {
            chat_id: 300,
            title: "Announcements".into(),
            is_channel: true,
            is_group: false,
            is_muted: true,
            archived: false,
            order: 900,
            is_pinned: false,
        },
        // Archived chat
        RecordedEvent::Chat {
            chat_id: 400,
            title: "Old Project".into(),
            is_channel: false,
            is_group: true,
            is_muted: true,
            archived: true,
            order: 500,
            is_pinned: false,
        },
        // Live incoming messages before disconnect
        RecordedEvent::NewMessage {
            chat_id: 200,
            message_id: 10,
            sender_user_id: 2,
            text: "secret personal message".into(),
            timestamp: 1_700_000_010,
            pts: Some(1),
            pts_count: 1,
            order: None,
        },
        RecordedEvent::NewMessage {
            chat_id: 300,
            message_id: 11,
            sender_user_id: 3,
            text: "channel post".into(),
            timestamp: 1_700_000_020,
            pts: Some(2),
            pts_count: 1,
            order: None,
        },
        // User sends a reply in chat 200 (must NOT increment unread_count)
        RecordedEvent::NewMessage {
            chat_id: 200,
            message_id: 12,
            sender_user_id: 1,
            text: "my outgoing reply".into(),
            timestamp: 1_700_000_030,
            pts: Some(3),
            pts_count: 1,
            order: None,
        },
        // User reads chat 200
        RecordedEvent::ReadInbox {
            chat_id: 200,
            last_read_inbox_message_id: 12,
            unread_count: 0,
        },
        // 6 hours offline: server accumulates messages, a mute change, and an archive move.
        // Reconnect sees pts jump from 3 -> 20, triggering updates.getDifference!
        RecordedEvent::OfflineDisconnect {
            hours: 6,
            trigger_after_reconnect: Some(Box::new(RecordedEvent::NewMessage {
                chat_id: 100,
                message_id: 50,
                sender_user_id: 100,
                text: "just arrived after reconnect".into(),
                timestamp: 1_700_021_650,
                pts: Some(20),
                pts_count: 1,
                order: None,
            })),
            missed_events: vec![
                RecordedEvent::NewMessage {
                    chat_id: 200,
                    message_id: 31,
                    sender_user_id: 4,
                    text: "missed message 1 while offline".into(),
                    timestamp: 1_700_010_000,
                    pts: None,
                    pts_count: 0,
                    order: None,
                },
                RecordedEvent::NewMessage {
                    chat_id: 200,
                    message_id: 32,
                    sender_user_id: 5,
                    text: "missed message 2 while offline".into(),
                    timestamp: 1_700_015_000,
                    pts: None,
                    pts_count: 0,
                    order: None,
                },
                RecordedEvent::MoveList {
                    chat_id: 400,
                    archived: false,
                    order: 1_700_018_000 << 32,
                    is_pinned: false,
                },
                RecordedEvent::Mute {
                    chat_id: 400,
                    is_muted: false,
                },
                RecordedEvent::NewMessage {
                    chat_id: 400,
                    message_id: 41,
                    sender_user_id: 9,
                    text: "unarchived ping".into(),
                    timestamp: 1_700_019_000,
                    pts: None,
                    pts_count: 0,
                    order: None,
                },
            ],
            resumed_pts: 20,
        },
        // Mark chat 300 explicitly unread even while muted
        RecordedEvent::MarkUnread {
            chat_id: 300,
            is_marked_as_unread: true,
        },
    ]
}

#[test]
fn sanitizer_strips_pii_and_round_trips_jsonl() {
    let raw = realistic_transcript_with_offline_gap();
    let sanitized = sanitize_transcript(&raw);
    let jsonl = to_jsonl(&sanitized).unwrap();
    assert!(!jsonl.contains("Alice Private"));
    assert!(!jsonl.contains("secret personal message"));
    assert!(!jsonl.contains("missed message 1 while offline"));

    let parsed = from_jsonl(&jsonl).unwrap();
    assert_eq!(parsed, sanitized);
}

async fn assert_parity_on_db(db: EngineDb) {
    let dir = tempfile::tempdir().unwrap();
    let transcript = sanitize_transcript(&realistic_transcript_with_offline_gap());
    let oracle = replay_tdlib_oracle(&transcript);
    let engine = replay_engine(&transcript, db, dir.path()).await.unwrap();

    // Pinned chat 100 stays first; unmuted main unread = 1 (chat 100) + 2 (chat 200) + 1 (chat 400) = 4.
    // Muted chat 300 has unread_count=1 and is_marked_as_unread=true, excluded from unmuted total.
    assert_eq!(oracle.main_list[0].chat_id, 100);
    assert!(oracle.main_list[0].is_pinned);
    assert_eq!(oracle.unmuted_main_unread_total, 4);
    assert!(oracle.archive_list.is_empty());

    assert_eq!(
        engine.live_snapshot, oracle,
        "live engine replay must match TDLib oracle"
    );
    assert_eq!(
        engine.cold_restart_snapshot, oracle,
        "cold restart hydration from DB must match TDLib oracle"
    );
}

#[tokio::test]
async fn replay_matches_tdlib_oracle_on_memory_db() {
    assert_parity_on_db(EngineDb::memory()).await;
}

#[cfg(feature = "sqlite")]
#[tokio::test]
async fn replay_matches_tdlib_oracle_on_sqlite_db() {
    let dir = tempfile::tempdir().unwrap();
    let db = EngineDb::open_sqlite(dir.path().join("replay.db")).unwrap();
    assert_parity_on_db(db).await;
}

#[cfg(feature = "turso")]
#[tokio::test]
async fn replay_matches_tdlib_oracle_on_turso_db() {
    let dir = tempfile::tempdir().unwrap();
    let db = EngineDb::open_turso(dir.path().join("replay_turso.db"))
        .await
        .unwrap();
    assert_parity_on_db(db).await;
}
