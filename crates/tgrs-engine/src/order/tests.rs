use tgrs_core::model::{TdChatList, TdMessageSender};

use super::*;

fn chat(positions: Vec<ChatPosition>, last_message: Option<MessageEntry>) -> ChatRecord {
    ChatRecord {
        id: 10,
        positions,
        last_message,
        ..ChatRecord::default()
    }
}

fn at(order: i64, is_pinned: bool) -> ChatPosition {
    ChatPosition {
        list: TdChatList::Main,
        order,
        is_pinned,
    }
}

#[test]
fn a_pinned_chat_is_over_each_message_there_can_be() {
    let last = MessageEntry::plain(
        i64::from(i32::MAX),
        TdMessageSender::User(1),
        "",
        PINNED as i32,
    );
    assert!(pinned(1) > by_message(&last));
    assert!(pinned(1) > pinned(0));
    let empty = chat(Vec::new(), None);
    let written = chat(Vec::new(), Some(last));
    assert!(unpinned(&empty) > 0 && unpinned(&empty) < unpinned(&written));

    let others = [
        at(pinned(0), true),
        at(pinned(4), true),
        at(i64::MAX, false),
    ];
    assert_eq!(pinned_over(others.iter()), pinned(5));
    assert_eq!(pinned_over([].iter()), pinned(0));
}

#[test]
fn a_chat_that_an_older_version_saved_is_where_it_belongs() {
    let last = || MessageEntry::plain(7, TdMessageSender::User(1), "", 1_700_000_000);
    let orders = |mut chat: ChatRecord| {
        renew(&mut chat);
        let orders = chat.positions.iter().map(|p| p.order);
        orders.collect::<Vec<_>>()
    };
    // One pinned chat over the other, whatever was written in them
    let old = vec![at((1 << 40) + 999_999, true), at((1 << 40) + 999_998, true)];
    let new = orders(chat(old, Some(last())));
    assert!(new[0] > new[1] && new[1] >= pinned(0), "{new:?}");
    // They are as they were the next time
    let same = vec![at(new[0], true), at(new[1], true)];
    assert_eq!(orders(chat(same, Some(last()))), new);

    // A chat without news had seconds only
    let place = by_message(&last());
    let others = vec![at(1_700_000_000, false), at(place, false), at(0, false)];
    assert_eq!(orders(chat(others, Some(last()))), [place, place, 0]);
    assert_eq!(orders(chat(vec![at(5, false)], None)), [5]);
}
