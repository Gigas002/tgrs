use grammers_session::Session;
use grammers_session::types::{PeerId, PeerInfo};
use tgrs_core::model::UserStatusKind;

use super::super::tests::{offline_transport, tl_message};
use super::*;
use crate::db::{ChannelStreamState, StreamState};

fn user(id: i64) -> tl::enums::Peer {
    tl::enums::Peer::User(tl::types::PeerUser { user_id: id })
}

fn channel(id: i64) -> tl::enums::Peer {
    tl::enums::Peer::Channel(tl::types::PeerChannel { channel_id: id })
}

fn convert_one(update: impl Into<tl::enums::Update>) -> Option<EngineUpdate> {
    let mut updates = offline_transport().convert(vec![update.into()], &[], &[]);
    assert!(updates.len() <= 1, "{updates:?}");
    updates.pop()
}

#[test]
fn new_and_edited_messages_come_without_a_sequence_number() {
    let mut message = tl_message(7, channel(5));
    message.silent = true;
    message.reply_to = Some(
        tl::types::MessageReplyHeader {
            reply_to_scheduled: false,
            forum_topic: true,
            quote: false,
            reply_to_ephemeral: false,
            reply_to_msg_id: Some(6),
            reply_to_peer_id: None,
            reply_from: None,
            reply_media: None,
            reply_to_top_id: Some(3),
            quote_text: None,
            quote_entities: None,
            quote_offset: None,
            todo_item_id: None,
            poll_option: None,
            quote_rich: None,
        }
        .into(),
    );
    let new = convert_one(tl::types::UpdateNewChannelMessage {
        message: message.clone().into(),
        pts: 10,
        pts_count: 1,
    });
    let Some(EngineUpdate::NewMessage {
        chat_id,
        topic,
        message: entry,
        pts,
        silent,
        ..
    }) = new
    else {
        panic!("{new:?}");
    };
    assert_eq!((chat_id, entry.id()), (-1_000_000_000_005, 7));
    assert_eq!(topic, Some(MessageTopicRef::Forum(3)));
    assert_eq!((pts, silent), (None, true));

    let edited = convert_one(tl::types::UpdateEditMessage {
        message: tl_message(8, user(9)).into(),
        pts: 11,
        pts_count: 1,
    });
    assert!(
        matches!(&edited, Some(EngineUpdate::MessageEdited { chat_id: 9, message, pts: None, .. })
            if message.id() == 8),
        "{edited:?}"
    );
}

#[test]
fn deletions_name_a_channel_or_no_chat() {
    let account = convert_one(tl::types::UpdateDeleteMessages {
        messages: vec![1, 2],
        pts: 10,
        pts_count: 2,
    });
    assert!(
        matches!(&account, Some(EngineUpdate::AccountMessagesDeleted { message_ids })
            if message_ids == &[1, 2]),
        "{account:?}"
    );
    let in_channel = convert_one(tl::types::UpdateDeleteChannelMessages {
        channel_id: 5,
        messages: vec![3],
        pts: 10,
        pts_count: 1,
    });
    assert!(
        matches!(&in_channel, Some(EngineUpdate::MessagesDeleted {
            chat_id: -1_000_000_000_005,
            message_ids,
            pts: None,
            ..
        }) if message_ids == &[3]),
        "{in_channel:?}"
    );
    // What our own requests come back as, to keep the count
    let nothing = convert_one(tl::types::UpdateDeleteMessages {
        messages: Vec::new(),
        pts: 10,
        pts_count: 0,
    });
    assert!(nothing.is_none(), "{nothing:?}");
}

#[test]
fn reading_presence_and_activity_are_converted() {
    let read = convert_one(tl::types::UpdateReadChannelInbox {
        folder_id: None,
        channel_id: 5,
        max_id: 40,
        still_unread_count: 2,
        pts: 1,
    });
    assert!(
        matches!(
            read,
            Some(EngineUpdate::ChatReadInbox {
                chat_id: -1_000_000_000_005,
                last_read_inbox_message_id: 40,
                unread_count: 2,
            })
        ),
        "{read:?}"
    );
    let read = convert_one(tl::types::UpdateReadHistoryOutbox {
        peer: user(9),
        max_id: 41,
        pts: 1,
        pts_count: 1,
    });
    assert!(
        matches!(
            read,
            Some(EngineUpdate::ChatReadOutbox {
                chat_id: 9,
                last_read_outbox_message_id: 41,
            })
        ),
        "{read:?}"
    );
    let status = convert_one(tl::types::UpdateUserStatus {
        user_id: 9,
        status: tl::types::UserStatusOnline { expires: 60 }.into(),
    });
    assert!(
        matches!(
            status,
            Some(EngineUpdate::UserStatus {
                user_id: 9,
                status: UserStatusKind::Online { expires: 60 },
            })
        ),
        "{status:?}"
    );
    let typing = |action| {
        convert_one(tl::types::UpdateUserTyping {
            user_id: 9,
            top_msg_id: None,
            action,
        })
    };
    let started = typing(tl::enums::SendMessageAction::SendMessageTypingAction);
    let stopped = typing(tl::enums::SendMessageAction::SendMessageCancelAction);
    for (update, expected) in [(started, Some(ActivityKind::Typing)), (stopped, None)] {
        assert!(
            matches!(&update, Some(EngineUpdate::ChatActivity { chat_id: 9, kind, .. })
                if *kind == expected),
            "{update:?}"
        );
    }
}

#[test]
fn what_another_device_marks_is_converted() {
    let marked = convert_one(tl::types::UpdateDialogUnreadMark {
        unread: true,
        peer: tl::types::DialogPeer { peer: user(9) }.into(),
        saved_peer_id: None,
    });
    assert!(
        matches!(
            marked,
            Some(EngineUpdate::ChatMarkedAsUnread {
                chat_id: 9,
                is_marked_as_unread: true,
            })
        ),
        "{marked:?}"
    );
    let pinned = offline_transport().convert(
        vec![
            tl::types::UpdatePinnedMessages {
                pinned: true,
                peer: user(9),
                messages: vec![3, 4],
                pts: 1,
                pts_count: 1,
            }
            .into(),
        ],
        &[],
        &[],
    );
    let ids: Vec<i64> = pinned
        .iter()
        .map(|update| match update {
            EngineUpdate::MessagePinned {
                chat_id: 9,
                message_id,
                is_pinned: true,
            } => *message_id,
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(ids, [3, 4]);
}

#[test]
fn self_destructing_media_stays_a_text_in_updates() {
    let mut message = tl_message(7, user(9));
    message.media = Some(
        tl::types::MessageMediaPhoto {
            spoiler: false,
            live_photo: false,
            photo: None,
            ttl_seconds: Some(10),
            video: None,
        }
        .into(),
    );
    let new = convert_one(tl::types::UpdateNewMessage {
        message: message.into(),
        pts: 10,
        pts_count: 1,
    });
    let Some(EngineUpdate::NewMessage { message, .. }) = new else {
        panic!("{new:?}");
    };
    assert!(message.media().is_none());
}

#[tokio::test]
async fn the_next_run_continues_where_this_one_stopped() {
    let db = {
        let transport = offline_transport();
        transport.session.remember_channel(5, -77);
        let state = grammers_session::types::UpdatesState {
            pts: 100,
            qts: 2,
            date: 1_700_000_000,
            seq: 4,
            channels: vec![grammers_session::types::ChannelState { id: 5, pts: 30 }],
        };
        let state = SessionUpdateState::All(state);
        transport.session.set_update_state(state).await.unwrap();
        transport.session.db.clone()
    };
    let saved = StreamState {
        pts: 100,
        qts: 2,
        date: 1_700_000_000,
        seq: 4,
        channels: vec![ChannelStreamState {
            id: 5,
            pts: 30,
            access_hash: Some(-77),
        }],
    };
    assert_eq!(db.load_stream_state().await.unwrap(), Some(saved));

    let next = super::super::EngineSessionAdapter::new(db, Default::default(), true);
    assert!(next.restore_updates_state().await.unwrap());
    let state = next.updates_state().await.unwrap();
    assert_eq!((state.pts, state.channels.len()), (100, 1));
    // Without its hash, a channel's missed updates, deletions too, would never be asked for
    let peer = next.peer(PeerId::channel(5).unwrap()).await.unwrap();
    assert!(
        matches!(&peer, Some(PeerInfo::Channel { id: 5, auth: Some(auth), .. })
            if auth.hash() == -77),
        "{peer:?}"
    );

    // Signing out leaves an empty state
    let state = SessionUpdateState::All(Default::default());
    next.set_update_state(state).await.unwrap();
    assert!(!next.restore_updates_state().await.unwrap());

    let fresh = offline_transport();
    assert!(!fresh.session.restore_updates_state().await.unwrap());
}

#[test]
fn a_partial_user_changes_nothing_known() {
    // Regression: the hash of a `min` user replaced the good one, and sending to them failed.
    let transport = offline_transport();
    let mut known = super::super::tests::tl_user(9);
    known.access_hash = Some(1);
    let mut partial = known.clone();
    partial.min = true;
    partial.access_hash = Some(2);
    let updates = transport.convert(Vec::new(), &[known.into()], &[]);
    assert!(matches!(updates[..], [EngineUpdate::User(_)]));
    let updates = transport.convert(Vec::new(), &[partial.into()], &[]);
    assert!(updates.is_empty(), "{updates:?}");
    assert_eq!(transport.peers.lock().unwrap().user_hashes[&9], 1);
}

#[test]
fn desktop_updates_cover_drafts_pins_folders_blocks_and_forum_topics() {
    let draft = convert_one(tl::types::UpdateDraftMessage {
        peer: channel(5),
        top_msg_id: Some(12),
        saved_peer_id: None,
        draft: tl::types::DraftMessage {
            no_webpage: false,
            invert_media: false,
            reply_to: None,
            message: "work in progress".into(),
            entities: None,
            date: 100,
            media: None,
            effect: None,
            suggested_post: None,
            ai_style: None,
            rich_message: None,
        }
        .into(),
    });
    assert!(matches!(
        draft,
        Some(EngineUpdate::ChatDraft {
            chat_id: -1_000_000_000_005,
            topic_id: Some(12),
            ref draft,
        }) if draft == "work in progress"
    ));

    let pinned = convert_one(tl::types::UpdateDialogPinned {
        pinned: true,
        folder_id: Some(0),
        peer: tl::types::DialogPeer { peer: user(9) }.into(),
    });
    assert!(matches!(
        pinned,
        Some(EngineUpdate::ChatPinned {
            chat_id: 9,
            list: TdChatList::Main,
            is_pinned: true,
        })
    ));

    let moved = convert_one(tl::types::UpdateFolderPeers {
        folder_peers: vec![
            tl::types::FolderPeer {
                peer: user(9),
                folder_id: 1,
            }
            .into(),
        ],
        pts: 1,
        pts_count: 1,
    });
    assert!(matches!(
        moved,
        Some(EngineUpdate::ChatFolderMoved {
            chat_id: 9,
            list: TdChatList::Archive,
        })
    ));

    let blocked = convert_one(tl::types::UpdatePeerBlocked {
        blocked: true,
        blocked_my_stories_from: false,
        peer_id: user(9),
    });
    assert!(matches!(
        blocked,
        Some(EngineUpdate::ChatBlocked {
            chat_id: 9,
            is_blocked: true,
        })
    ));

    let topic_read = convert_one(tl::types::UpdateReadHistoryInbox {
        folder_id: None,
        peer: channel(5),
        max_id: 99,
        still_unread_count: 0,
        top_msg_id: Some(12),
        pts: 1,
        pts_count: 0,
    });
    assert!(matches!(
        topic_read,
        Some(EngineUpdate::TopicReadInbox {
            chat_id: -1_000_000_000_005,
            topic_id: 12,
            last_read_inbox_message_id: 99,
            unread_count: 0,
        })
    ));

    let topic_pin = convert_one(tl::types::UpdatePinnedForumTopic {
        pinned: true,
        peer: channel(5),
        topic_id: 12,
    });
    assert!(matches!(
        topic_pin,
        Some(EngineUpdate::TopicPinned {
            chat_id: -1_000_000_000_005,
            topic_id: 12,
            is_pinned: true,
        })
    ));
}

#[test]
fn what_is_played_on_another_device_is_heard() {
    let heard = |update| match update {
        Some(EngineUpdate::MessagesHeard {
            chat_id,
            message_ids,
        }) => (chat_id, message_ids),
        other => panic!("{other:?}"),
    };
    let account = heard(convert_one(tl::types::UpdateReadMessagesContents {
        messages: vec![3, 4],
        pts: 1,
        pts_count: 2,
        date: None,
    }));
    assert_eq!(account, (None, vec![3, 4]));
    let channel = heard(convert_one(tl::types::UpdateChannelReadMessagesContents {
        channel_id: 5,
        top_msg_id: None,
        saved_peer_id: None,
        messages: vec![3],
    }));
    assert_eq!(channel, (Some(channel_to_bot_api_id(5)), vec![3]));
}
