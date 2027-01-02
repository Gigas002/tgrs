use tgrs_core::model::{ChatPeerKind, Media, MediaKind, TdMessageSender, UserKind};

use super::*;
use crate::{
    session::{Action, test_support::Harness},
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
        h.session.config.beside = Beside { share: true };
        h.session.message_vm(msg, false, true, false).shares
    })
}

fn text(sender: i64) -> MessageEntry {
    MessageEntry::plain(1, TdMessageSender::User(sender), "hi", 0)
}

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
    h.session.config.beside = Beside { share: true };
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
