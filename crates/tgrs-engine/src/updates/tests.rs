use std::sync::Arc;

use tgrs_core::client::Notification;
use tgrs_core::model::{
    ChatPeerKind, ChatPosition, ChatRecord, Media, MediaFile, MediaKind, MessageEntry, TdChatList,
    TdMessageSender,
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

fn private_chat(id: i64, last_message: MessageEntry, unread_count: i32) -> ChatRecord {
    ChatRecord {
        id,
        title: format!("Chat {id}"),
        peer: ChatPeerKind::Private { user_id: id },
        positions: vec![ChatPosition {
            list: TdChatList::Main,
            order: 100,
            is_pinned: false,
        }],
        last_message: Some(last_message),
        unread_count,
        ..ChatRecord::default()
    }
}

fn media_message(id: i64, sender: i64, kind: MediaKind, file_id: i32) -> MessageEntry {
    let file = |id| MediaFile {
        id,
        ..MediaFile::default()
    };
    let media = Media {
        kind,
        file: file(file_id),
        file_name: String::new(),
        mime_type: String::new(),
        duration_secs: 0,
        width: 0,
        height: 0,
        minithumbnail: None,
        preview: Some(file(file_id)),
        thumbnail: Some(file(file_id + 1)),
        ..Media::default()
    };
    MessageEntry::with_media(id, TdMessageSender::User(sender), media, 1_700_000_000)
}

fn ids(messages: &[MessageEntry]) -> Vec<i64> {
    messages.iter().map(MessageEntry::id).collect()
}

/// An applier whose chat 10 is open and has the messages, the last one in the chat list too.
async fn with_open_chat(messages: Vec<MessageEntry>) -> (Arc<Store>, EngineDb, UpdateApplier) {
    let store = Arc::new(Store::default());
    store.set_me(1);
    let db = EngineDb::memory();
    let applier = UpdateApplier::new(store.clone(), db.clone(), UpdateState::default());
    let last = messages.last().unwrap().clone();
    let chat = private_chat(10, last, 1);
    applier.apply(EngineUpdate::Chat(chat)).await.unwrap();
    db.upsert_messages(10, None, &messages).await.unwrap();
    store.open_chat(10);
    store.open_chat_messages().insert_messages(messages);
    (store, db, applier)
}

#[tokio::test]
async fn a_deleted_message_is_forgotten_everywhere() {
    // Regression: a message someone else deleted stayed in the chat list, the pins and the cache.
    let kept = MessageEntry::plain(50, TdMessageSender::User(1), "kept", 1_700_000_000);
    let gone = media_message(51, 10, MediaKind::Photo, 700);
    let (store, db, applier) = with_open_chat(vec![kept.clone(), gone.clone()]).await;
    store.set_open_chat_pinned(vec![gone, kept]);

    // Telegram doesn't say which chat it was in
    let update = EngineUpdate::AccountMessagesDeleted {
        message_ids: vec![51, 9999],
    };
    let outcome = applier.apply(update).await.unwrap();

    assert_eq!(ids(&db.load_messages(10, None, 0, 9).await.unwrap()), [50]);
    assert_eq!(store.open_chat_messages().ordered_message_ids(), [50]);
    assert_eq!(ids(&store.open_chat_pinned_snapshot()), [50]);
    let chat = store.chat_list().remove(0);
    assert_eq!(chat.last_message.map(|m| m.id()), Some(50));
    assert_eq!(chat.unread_count, 0);
    let saved = db.load_chats().await.unwrap().remove(0);
    assert_eq!(saved.last_message.map(|m| m.id()), Some(50));
    assert_eq!(outcome.removed_files, [700, 701]);
    for notification in [
        Notification::OpenChatMessageChanged(51),
        Notification::OpenChatPinsChanged,
        Notification::ChatListChanged,
        Notification::UnreadCountChanged(0),
    ] {
        assert!(outcome.notifications.contains(&notification));
    }
}

#[tokio::test]
async fn deleting_by_id_alone_spares_channels() {
    let (store, db, applier) =
        with_open_chat(vec![media_message(51, 10, MediaKind::Photo, 700)]).await;
    let post = MessageEntry::plain(51, TdMessageSender::Chat(-1_000_000_000_007), "post", 1);
    let channel = private_chat(-1_000_000_000_007, post.clone(), 0);
    applier.apply(EngineUpdate::Chat(channel)).await.unwrap();
    db.upsert_messages(-1_000_000_000_007, None, &[post])
        .await
        .unwrap();

    let update = EngineUpdate::AccountMessagesDeleted {
        message_ids: vec![51],
    };
    applier.apply(update).await.unwrap();

    assert!(store.open_chat_messages().is_empty());
    let posts = db.load_messages(-1_000_000_000_007, None, 0, 9).await;
    assert_eq!(ids(&posts.unwrap()), [51]);
    let channel = store.chats().get(&-1_000_000_000_007).cloned().unwrap();
    assert!(channel.last_message.is_some());
}

#[tokio::test]
async fn files_other_messages_show_are_kept() {
    let (_store, _db, applier) = with_open_chat(vec![
        media_message(50, 10, MediaKind::Photo, 700),
        media_message(51, 10, MediaKind::Photo, 700),
        media_message(52, 10, MediaKind::Sticker, 800),
        media_message(53, 10, MediaKind::Document, 900),
    ])
    .await;
    let update = EngineUpdate::MessagesDeleted {
        chat_id: 10,
        message_ids: vec![51, 52, 53],
        pts: None,
        pts_count: 0,
    };
    let outcome = applier.apply(update).await.unwrap();
    assert_eq!(outcome.removed_files, [900, 901]);
}

#[tokio::test]
async fn an_expired_message_is_forgotten_everywhere() {
    // Regression: nothing kept track of a chat's auto-delete timer.
    let expires_at = |message: MessageEntry, at| message.with_expires_at(Some(at));
    let (store, db, applier) = with_open_chat(vec![
        expires_at(media_message(50, 10, MediaKind::Photo, 700), 3000),
        expires_at(media_message(51, 10, MediaKind::Photo, 800), 2000),
    ])
    .await;

    let early = applier.forget_expired(1999).await.unwrap();
    assert!(early.notifications.is_empty() && early.removed_files.is_empty());
    assert_eq!(store.open_chat_messages().ordered_message_ids(), [50, 51]);

    let outcome = applier.forget_expired(2000).await.unwrap();
    assert_eq!(outcome.removed_files, [800, 801]);
    assert_eq!(store.open_chat_messages().ordered_message_ids(), [50]);
    assert_eq!(ids(&db.load_messages(10, None, 0, 9).await.unwrap()), [50]);
    let last = store.chat_list().remove(0).last_message;
    assert_eq!(last.map(|m| m.id()), Some(50));
}

#[tokio::test]
async fn a_message_that_comes_twice_counts_once() {
    let (store, _db, applier) =
        with_open_chat(vec![media_message(50, 10, MediaKind::Photo, 700)]).await;
    let message = MessageEntry::plain(51, TdMessageSender::User(10), "hi", 1_700_000_001);
    let update = |message: &MessageEntry| EngineUpdate::NewMessage {
        chat_id: 10,
        topic: None,
        message: message.clone(),
        pts: None,
        pts_count: 0,
        silent: false,
        chat_order: None,
    };
    let is_alert = |n: &Notification| matches!(n, Notification::NewMessage(_));

    let first = applier.apply(update(&message)).await.unwrap();
    let added = Notification::OpenChatMessageAdded(51);
    assert!(first.notifications.contains(&added));
    assert!(first.notifications.iter().any(is_alert));
    let again = applier.apply(update(&message)).await.unwrap();
    assert!(!again.notifications.contains(&added));
    assert!(!again.notifications.iter().any(is_alert));
    assert_eq!(store.chat_list()[0].unread_count, 2, "one was there before");

    // An older one that arrives late isn't the chat's last
    let late = MessageEntry::plain(49, TdMessageSender::User(10), "late", 1_600_000_000);
    applier.apply(update(&late)).await.unwrap();
    let last = store.chat_list().remove(0).last_message;
    assert_eq!(last.map(|m| m.id()), Some(51));
}

#[tokio::test]
async fn advance_pts_handles_i32_max_without_overflow_panic() {
    let store = Arc::new(Store::default());
    let db = EngineDb::memory();
    let applier = UpdateApplier::new(
        store,
        db,
        UpdateState {
            pts: i32::MAX - 1,
            ..UpdateState::default()
        },
    );
    let outcome = applier
        .apply(EngineUpdate::NewMessage {
            chat_id: 1,
            topic: None,
            message: MessageEntry::plain(1, TdMessageSender::User(2), "hi", 1_700_000_000),
            pts: Some(i32::MAX),
            pts_count: 5,
            silent: false,
            chat_order: None,
        })
        .await
        .unwrap();
    assert!(outcome.gap_detected);
}

#[tokio::test]
async fn a_message_that_was_played_is_heard_everywhere() {
    let unheard = |id| media_message(id, 10, MediaKind::Voice, 700).with_unheard(true);
    let (store, db, applier) = with_open_chat(vec![unheard(50), unheard(51)]).await;
    let states = async || {
        let stored = db.load_messages(10, None, 0, 9).await.unwrap();
        let shown = store.open_chat_messages().ordered_messages();
        let listed = store.chat_list().remove(0).last_message;
        [stored, shown, Vec::from_iter(listed)]
            .map(|messages| messages.iter().map(MessageEntry::is_unheard).collect())
    };
    let all: [Vec<bool>; 3] = states().await;
    assert_eq!(all, [vec![true; 2], vec![true; 2], vec![true]]);

    // Telegram doesn't say which chat it is in
    let heard = |chat_id| EngineUpdate::MessagesHeard {
        chat_id,
        message_ids: vec![51, 9999],
    };
    let outcome = applier.apply(heard(None)).await.unwrap();
    assert_eq!(
        states().await,
        [vec![true, false], vec![true, false], vec![false]]
    );
    let changed = [
        Notification::OpenChatMessageChanged(51),
        Notification::ChatListChanged,
    ];
    assert_eq!(outcome.notifications, changed);
    let again = applier.apply(heard(Some(10))).await.unwrap();
    assert_eq!(again.notifications, []);
}

/// Regression: each new message put its chat over the pinned ones, which were out of sight soon.
#[tokio::test]
async fn pinned_chats_stay_over_those_with_new_messages() {
    let store = Arc::new(Store::default());
    let db = EngineDb::memory();
    let applier = UpdateApplier::new(store.clone(), db, UpdateState::default());
    let message = |chat: i64, timestamp: i32| {
        let sender = TdMessageSender::User(chat);
        MessageEntry::plain(i64::from(timestamp), sender, "hi", timestamp)
    };
    let list = TdChatList::Main;
    let mut updates = Vec::new();
    for id in 10..14 {
        // The one with the lowest number has the newest message
        let chat = private_chat(id, message(id, 1_700_000_000 - id as i32), 0);
        updates.push(EngineUpdate::Chat(chat));
    }
    let news = |chat_id, timestamp| EngineUpdate::NewMessage {
        chat_id,
        topic: None,
        message: message(chat_id, timestamp),
        pts: None,
        pts_count: 0,
        silent: false,
        chat_order: None,
    };
    updates.push(news(13, 1_700_000_001));
    let chat_ids = vec![12, 11];
    updates.push(EngineUpdate::PinnedChatsReordered { list, chat_ids });
    updates.push(news(10, 1_700_000_002));
    updates.push(news(11, 1_700_000_003));
    for update in updates {
        applier.apply(update).await.unwrap();
    }
    let listed = || {
        let chats = store.chat_list().into_iter();
        chats
            .map(|chat| (chat.chat_id, chat.is_pinned))
            .collect::<Vec<_>>()
    };
    assert_eq!(listed(), [(12, true), (11, true), (10, false), (13, false)]);

    // Another one is over those that were there, and one that is there stays
    let pin = |chat_id, is_pinned| EngineUpdate::ChatPinned {
        chat_id,
        list,
        is_pinned,
    };
    applier.apply(pin(13, true)).await.unwrap();
    applier.apply(pin(11, true)).await.unwrap();
    assert_eq!(listed(), [(13, true), (12, true), (11, true), (10, false)]);
    // Without its pin a chat is where its message has it
    applier.apply(pin(12, false)).await.unwrap();
    applier.apply(pin(11, false)).await.unwrap();
    assert_eq!(
        listed(),
        [(13, true), (11, false), (10, false), (12, false)]
    );
    let archive = EngineUpdate::ChatFolderMoved {
        chat_id: 13,
        list: TdChatList::Archive,
    };
    applier.apply(archive).await.unwrap();
    applier.apply(news(10, 1_700_000_004)).await.unwrap();
    assert_eq!(listed(), [(10, false), (11, false), (12, false)]);
    assert!(!store.archived_chat_list()[0].is_pinned);
}
