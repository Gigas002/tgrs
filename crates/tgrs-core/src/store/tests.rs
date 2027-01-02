use crate::model::{
    ChatKind, ChatPeerKind, ChatPosition, ChatRecord, FileProgress, Media, MediaFile, MediaKind,
    MessageEntry, MessageTopicRef, TdChatList, TdMessageSender, TopicEntry, TopicInfoUpdate,
    TransferPurpose, TransferState, UserKind, UserRecord, UserStatusKind,
};

use super::Store;

#[test]
fn chat_list_orders_by_position_and_separates_archive() {
    let store = Store::default();
    store.set_me(1);
    store.users().insert(
        2,
        UserRecord {
            id: 2,
            first_name: "Alice".to_owned(),
            status: UserStatusKind::Online { expires: 100 },
            kind: UserKind::Regular,
            ..UserRecord::default()
        },
    );
    store.upsert_chat(ChatRecord {
        id: 10,
        title: "Older".to_owned(),
        peer: ChatPeerKind::Private { user_id: 2 },
        positions: vec![ChatPosition {
            list: TdChatList::Main,
            order: 100,
            is_pinned: false,
        }],
        ..ChatRecord::default()
    });
    store.upsert_chat(ChatRecord {
        id: 20,
        title: "Pinned".to_owned(),
        peer: ChatPeerKind::Supergroup {
            group_id: 20,
            is_channel: true,
        },
        positions: vec![ChatPosition {
            list: TdChatList::Main,
            order: 500,
            is_pinned: true,
        }],
        ..ChatRecord::default()
    });
    store.upsert_chat(ChatRecord {
        id: 30,
        title: "Archived".to_owned(),
        peer: ChatPeerKind::BasicGroup { group_id: 30 },
        unread_count: 3,
        positions: vec![ChatPosition {
            list: TdChatList::Archive,
            order: 200,
            is_pinned: false,
        }],
        ..ChatRecord::default()
    });

    let main = store.chat_list();
    assert_eq!(main.len(), 2);
    assert_eq!(main[0].chat_id, 20);
    assert!(main[0].is_pinned);
    assert_eq!(main[0].kind, ChatKind::Channel);
    assert_eq!(main[1].chat_id, 10);
    assert!(main[1].is_online);

    let archive = store.archived_chat_list();
    assert_eq!(archive.len(), 1);
    assert_eq!(archive[0].chat_id, 30);
    assert_eq!(store.archive_entry().unwrap().unread_count, 1);
}

#[test]
fn topic_updates_and_file_progress_work_without_tdlib() {
    let store = Store::default();
    store.set_open_chat_id_i64(50);
    assert!(!store.is_last(3));
    let last_message = MessageEntry::plain(3, TdMessageSender::User(1), "hi", 0);
    store.upsert_chat(ChatRecord {
        id: 50,
        last_message: Some(last_message),
        ..ChatRecord::default()
    });
    assert!(store.is_last(3) && !store.is_last(2));
    store.set_open_chat_is_forum(true);
    store.set_open_chat_topics(vec![TopicEntry {
        chat_id: 50,
        topic_id: 1,
        name: "General".to_owned(),
        order: 10,
        is_general: true,
        ..TopicEntry::default()
    }]);
    assert!(store.set_open_chat_topic_info(&TopicInfoUpdate {
        chat_id: 50,
        topic_id: 2,
        name: "Rust".to_owned(),
        is_general: false,
        is_closed: false,
        is_hidden: false,
    }));
    let msg = MessageEntry::plain(99, TdMessageSender::User(7), "hello", 10);
    assert!(store.add_open_chat_topic_message(Some(MessageTopicRef::Forum(2)), &msg));
    let topics = store.open_chat_topics_snapshot();
    assert_eq!(topics[0].topic_id, 2);
    assert_eq!(topics[0].unread_count, 1);

    let media = Media {
        kind: MediaKind::Document,
        file: MediaFile {
            id: 7,
            size: 1000,
            ..MediaFile::default()
        },
        file_name: "notes.txt".to_owned(),
        mime_type: "text/plain".to_owned(),
        duration_secs: 0,
        width: 0,
        height: 0,
        minithumbnail: None,
        preview: None,
        thumbnail: None,
        ..Media::default()
    };
    assert!(!store.has_file(&media.file));
    store.start_transfer(&media, TransferPurpose::Save);
    assert!(store.apply_file_progress(&FileProgress {
        file_id: 7,
        downloaded_size: 1000,
        size: 1000,
        expected_size: 1000,
        local_path: "/tmp/notes.txt".to_owned(),
        is_downloading_completed: true,
    }));
    let transfer = store.transfer(7).unwrap();
    assert_eq!(transfer.state, TransferState::Done);
    assert!(transfer.media.file.is_downloaded);
    assert!(store.has_file(&media.file));
    store.set_files([7], false);
    assert!(!store.has_file(&media.file));
}

#[test]
fn a_cancelled_download_starts_from_nothing() {
    let store = Store::default();
    let media = Media {
        file: MediaFile {
            id: 7,
            size: 1000,
            ..MediaFile::default()
        },
        ..Media::default()
    };
    let half = FileProgress {
        file_id: 7,
        downloaded_size: 500,
        size: 1000,
        expected_size: 1000,
        local_path: String::new(),
        is_downloading_completed: false,
    };
    // A paused one goes on from where it was
    for (stopped, left) in [(TransferState::Paused, 500), (TransferState::Cancelled, 0)] {
        store.start_transfer(&media, TransferPurpose::Save);
        store.apply_file_progress(&half);
        store.set_transfer_state(7, stopped);
        store.start_transfer(&media, TransferPurpose::Save);
        assert_eq!(store.transfer(7).unwrap().downloaded, left);
    }
}

#[test]
fn ordered_chat_eq_is_consistent_with_ord() {
    // Regression: `OrderedChat` derived `Eq` on `position.is_pinned` while `Ord` ignored it,
    // violating `BTreeSet`'s `a.cmp(b) == Equal <=> a == b` contract.
    let a = crate::model::OrderedChat {
        chat_id: 10,
        position: ChatPosition {
            list: TdChatList::Main,
            order: 100,
            is_pinned: false,
        },
    };
    let b = crate::model::OrderedChat {
        chat_id: 10,
        position: ChatPosition {
            list: TdChatList::Main,
            order: 100,
            is_pinned: true,
        },
    };
    assert_eq!(a.cmp(&b) == std::cmp::Ordering::Equal, a == b);
}

#[test]
fn sender_photo_does_not_lock_chats_while_holding_users() {
    // Regression: `sender_photo` held the `users` MutexGuard across `self.chats()`,
    // creating a lock-order inversion against `chat_list` / `profile` (`chats -> users`).
    let store = Store::default();
    store.users().insert(
        5,
        UserRecord {
            id: 5,
            first_name: "Alice".to_owned(),
            ..UserRecord::default()
        },
    );
    store.chats().insert(
        5,
        ChatRecord {
            id: 5,
            title: "Alice".to_owned(),
            photo: Some(MediaFile {
                id: 99,
                local_path: String::new(),
                is_downloaded: false,
                size: 10,
            }),
            ..ChatRecord::default()
        },
    );
    let photo = store.sender_photo(TdMessageSender::User(5)).unwrap();
    assert_eq!(photo.id, 99);
}
