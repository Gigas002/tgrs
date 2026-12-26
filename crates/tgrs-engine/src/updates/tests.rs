use std::sync::Arc;

use tgrs_core::client::Notification;
use tgrs_core::model::{
    ChatPeerKind, ChatPosition, ChatRecord, MessageEntry, TdChatList, TdMessageSender,
};
use tgrs_core::store::Store;

use crate::db::{EngineDb, UpdateState};

use super::*;

#[tokio::test]
async fn tracks_pts_gaps_unread_totals_and_open_chat_messages() {
    let store = Arc::new(Store::default());
    store.set_me(1);
    let db = EngineDb::memory();
    let applier = UpdateApplier::new(store.clone(), db.clone(), UpdateState::default());

    let chat = ChatRecord {
        id: 10,
        title: "Alice".into(),
        peer: ChatPeerKind::Private { user_id: 10 },
        positions: vec![ChatPosition {
            list: TdChatList::Main,
            order: 100,
            is_pinned: false,
        }],
        ..ChatRecord::default()
    };
    applier.apply(EngineUpdate::Chat(chat)).await.unwrap();
    store.open_chat(10);

    // Normal contiguous pts progression.
    let m1 = MessageEntry::plain(50, TdMessageSender::User(10), "hello", 1_700_000_001);
    let out1 = applier
        .apply(EngineUpdate::NewMessage {
            chat_id: 10,
            topic: None,
            message: m1,
            pts: Some(10),
            pts_count: 1,
            silent: false,
            chat_order: None,
        })
        .await
        .unwrap();
    assert!(!out1.gap_detected);
    assert!(
        out1.notifications
            .contains(&Notification::OpenChatMessageAdded(50))
    );
    assert!(
        out1.notifications
            .contains(&Notification::UnreadCountChanged(1))
    );

    // Duplicate pts is ignored idempotently.
    let dup = applier
        .apply(EngineUpdate::NewMessage {
            chat_id: 10,
            topic: None,
            message: MessageEntry::plain(50, TdMessageSender::User(10), "hello", 1_700_000_001),
            pts: Some(10),
            pts_count: 1,
            silent: false,
            chat_order: None,
        })
        .await
        .unwrap();
    assert!(!dup.gap_detected);
    assert!(dup.notifications.is_empty());

    // Jumping pts from 10 to 15 (pts_count=1) flags a gap and records it in DB.
    let m2 = MessageEntry::plain(55, TdMessageSender::User(10), "after gap", 1_700_000_020);
    let out2 = applier
        .apply(EngineUpdate::NewMessage {
            chat_id: 10,
            topic: None,
            message: m2,
            pts: Some(15),
            pts_count: 1,
            silent: false,
            chat_order: None,
        })
        .await
        .unwrap();
    assert!(out2.gap_detected);
    assert_eq!(db.load_history_gaps(10, None).await.unwrap().len(), 1);
    assert_eq!(store.chat_list()[0].unread_count, 2);

    // Reading inbox resets unread total to 0.
    let read = applier
        .apply(EngineUpdate::ChatReadInbox {
            chat_id: 10,
            last_read_inbox_message_id: 55,
            unread_count: 0,
        })
        .await
        .unwrap();
    assert!(
        read.notifications
            .contains(&Notification::UnreadCountChanged(0))
    );
}
