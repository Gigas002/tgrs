use std::time::Duration;

use tgrs_core::model::{ChatPeerKind, Media, MediaKind, TdMessageSender, UserKind};

use super::*;
use crate::{
    session::{Action, MessageOp, pointed::Spot, test_support::Harness},
    theme::chat::{Bare, Beside},
};

const ME: i64 = 1;
const ALICE: i64 = 101;

/// Which of these `messages` have a button to forward them in a chat with `peer`.
fn shares<const N: usize>(peer: ChatPeerKind, messages: [&MessageEntry; N]) -> [bool; N] {
    let mut h = Harness::new();
    h.session.config.bare = Bare::Floating;
    let open = h.session.store.open_chat_id_i64();
    h.session.store.chats().get_mut(&open).unwrap().peer = peer;
    messages.map(|msg| {
        h.session.config.beside = Beside::default();
        assert!(!h.session.message_vm(msg, false, true, false).shares);
        h.session.config.beside = SHARE;
        h.session.message_vm(msg, false, true, false).shares
    })
}

fn text(sender: i64) -> MessageEntry {
    MessageEntry::plain(1, TdMessageSender::User(sender), "hi", 0)
}

const SHARE: Beside = Beside {
    share: true,
    reply: false,
    react: false,
};

const PRIVATE: ChatPeerKind = ChatPeerKind::Private { user_id: ALICE };

#[test]
fn posts_of_channels_are_forwarded_by_a_button_beside_them() {
    let mut protected = text(ALICE);
    protected.set_can_be_forwarded(false);
    let channel = ChatPeerKind::Supergroup {
        group_id: 5,
        is_channel: true,
    };
    assert_eq!(shares(channel, [&text(ALICE), &protected]), [true, false]);
    let post = |sender| {
        text(sender).with_forward_origin(Some(ForwardOrigin::Channel {
            chat_id: 5,
            signature: String::new(),
        }))
    };
    let messages = [&text(ALICE), &post(ALICE), &post(ME)];
    assert_eq!(shares(PRIVATE, messages), [false, true, false]);
    let saved = ChatPeerKind::Private { user_id: ME };
    assert_eq!(shares(saved, [&post(ALICE)]), [false]);
}

#[test]
fn so_is_what_a_bot_sends_beside_text() {
    let mut h = Harness::new();
    h.session.config.bare = Bare::Floating;
    h.session.config.beside = SHARE;
    let open = h.session.store.open_chat_id_i64();
    h.session.store.chats().get_mut(&open).unwrap().peer = PRIVATE;
    h.session.store.users().get_mut(&ALICE).unwrap().kind = UserKind::Bot;
    let media = |kind, sender| {
        let media = Media {
            kind,
            minithumbnail: Some("aGk=".to_owned()),
            ..Media::default()
        };
        MessageEntry::with_media(1, TdMessageSender::User(sender), media, 0)
    };
    let shares = |h: &Harness, msg| h.session.message_vm(&msg, false, true, false).shares;
    assert!(shares(&h, media(MediaKind::Photo, ALICE)));
    assert!(!shares(&h, media(MediaKind::Photo, ME)));
    assert!(!shares(&h, media(MediaKind::Sticker, ALICE)));
    assert!(!shares(&h, text(ALICE)));
    // The marks of the selected ones come
    let id = h.session.timeline.messages[0].id();
    h.act(Action::ToggleSelect(id));
    assert!(!shares(&h, media(MediaKind::Photo, ALICE)));
}

/// The corners of `message` for a pointer that is over it, in a chat with `peer` and with this
/// `theme`, at once and half a second later.
fn corners(peer: ChatPeerKind, message: &MessageEntry, theme: Beside) -> [Corners; 2] {
    let mut h = Harness::new();
    h.session.config.bare = Bare::Floating;
    h.session.config.beside = theme;
    let open = h.session.store.open_chat_id_i64();
    h.session.store.chats().get_mut(&open).unwrap().peer = peer;
    let look = |h: &Harness| h.session.message_vm(message, false, true, false).corners;
    assert_eq!(look(&h).now, [false; 3]);
    h.act(Action::PointedAt(message.id(), Spot::Bubble, true));
    let at_once = look(&h);
    h.wait(Duration::from_millis(500));
    [at_once, look(&h)]
}

#[test]
fn a_message_under_the_pointer_has_buttons_at_its_corners() {
    let beside = |reply, react| Beside {
        share: false,
        reply,
        react,
    };
    let seen = |peer, message: &MessageEntry, theme| {
        let corners = corners(peer, message, theme);
        corners.map(|corners| [corners.listens(), corners.now[0], corners.now[1]])
    };
    let group = ChatPeerKind::BasicGroup { group_id: 5 };
    let both = beside(true, true);
    let (reply, all) = ([true, true, false], [true; 3]);
    assert_eq!(seen(group, &text(ALICE), both), [reply, all]);
    assert_eq!(seen(group, &text(ALICE), beside(true, false)), [reply; 2]);
    let react = [[true, false, false], [true, false, true]];
    assert_eq!(seen(group, &text(ALICE), beside(false, true)), react);
    // One doesn't reply to oneself, and to a single person without it
    assert_eq!(seen(group, &text(ME), both), react);
    assert_eq!(seen(PRIVATE, &text(ALICE), both), react);
    let none = [[false; 3]; 2];
    assert_eq!(seen(PRIVATE, &text(ALICE), beside(true, false)), none);
    assert_eq!(seen(group, &text(ALICE), Beside::default()), none);
}

#[test]
fn a_reaction_takes_the_buttons_away() {
    let mut h = Harness::new();
    h.session.config.beside.react = true;
    let message = h.session.timeline.messages[0].clone();
    let id = message.id();
    let open = |h: &Harness| {
        h.session
            .message_vm(&message, false, true, false)
            .corners
            .now[2]
    };
    h.act(Action::PointedAt(id, Spot::Reactions, true));
    assert!(open(&h));
    h.act(Action::Message(MessageOp::React("👍".into()), id));
    assert!(!open(&h));
    // So does the next chat
    h.act(Action::PointedAt(id, Spot::Reactions, true));
    h.session.timeline.clear_for_chat_switch();
    assert!(!open(&h));
}
