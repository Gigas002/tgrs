use tgrs_core::model::{ChatPeerKind, ForwardOrigin, Media, TdMessageSender};

use super::*;
use crate::session::{test_support::Harness, view_model::message::AlbumTileVm};

const ME: i64 = 1;
const ALICE: i64 = 101;

/// A message with media of this `kind`, of which there is a picture.
fn media(kind: MediaKind, id: i64, sender: i64) -> MessageEntry {
    let media = Media {
        kind,
        minithumbnail: Some("aGk=".to_owned()),
        ..Media::default()
    };
    MessageEntry::with_media(id, TdMessageSender::User(sender), media, 0)
}

/// Their time waits for the pointer in the open chat, if that is with `peer`, and `last` its last
/// message.
fn waits<const N: usize>(
    peer: Option<ChatPeerKind>,
    last: i64,
    messages: [&MessageEntry; N],
) -> [bool; N] {
    let mut h = Harness::new();
    h.session.config.picture_time = PictureTime::Pointed;
    h.session.config.bare = crate::theme::chat::Bare::Floating;
    {
        let open = h.session.store.open_chat_id_i64();
        let mut chats = h.session.store.chats();
        let chat = chats.get_mut(&open).unwrap();
        let sender = TdMessageSender::User(ME);
        chat.last_message = Some(MessageEntry::plain(last, sender, "", 0));
        chat.peer = peer.unwrap_or(chat.peer);
    }
    messages.map(|msg| {
        let vm = h.session.message_vm(msg, false, true, false);
        h.session.config.picture_time = PictureTime::Always;
        assert!(!h.session.message_vm(msg, false, true, false).time_waits);
        h.session.config.picture_time = PictureTime::Pointed;
        vm.time_waits
    })
}

#[test]
fn the_time_on_a_picture_is_always_seen_on_the_users_own_last_one() {
    let photo = MediaKind::Photo;
    let [first, last] = [1, 2].map(|id| media(photo, id, ME));
    let theirs = media(photo, 2, ALICE);
    assert_eq!(
        waits(None, 2, [&first, &last, &theirs]),
        [true, false, true]
    );
    // But not that on a video, and not in "Saved Messages"
    let video = media(MediaKind::Video, 2, ME);
    assert_eq!(waits(None, 2, [&video]), [true]);
    let saved = ChatPeerKind::Private { user_id: ME };
    assert_eq!(waits(Some(saved), 2, [&last]), [true]);
    let text = MessageEntry::plain(1, TdMessageSender::User(ALICE), "hi", 0);
    assert_eq!(waits(None, 2, [&text]), [false]);
}

#[test]
fn the_last_message_can_be_one_of_an_album() {
    let mut h = Harness::new();
    h.session.config.picture_time = PictureTime::Pointed;
    let open = h.session.store.open_chat_id_i64();
    let [first, last] = [1, 2].map(|id| media(MediaKind::Photo, id, ME));
    h.session.store.chats().get_mut(&open).unwrap().last_message = Some(last.clone());
    let album = [&first, &last];
    let mut vm = h
        .session
        .message_vm_with_album(&first, &album, false, true, false);
    assert_eq!((vm.album.len(), vm.time_waits), (2, false));
    vm.album.retain(|tile: &AlbumTileVm| tile.message_id == 1);
    assert!(h.session.time_waits(&first, &vm));
}

#[test]
fn the_time_beside_what_has_no_bubble_is_always_seen_in_channels() {
    let sticker = media(MediaKind::Sticker, 1, ALICE);
    let from = |origin| sticker.clone().with_forward_origin(Some(origin));
    let of_ann = from(ForwardOrigin::User(ALICE));
    let post = from(ForwardOrigin::Channel {
        chat_id: 5,
        signature: String::new(),
    });
    let round = media(MediaKind::VideoNote, 1, ALICE);
    let all = [&sticker, &of_ann, &post, &round];
    assert_eq!(waits(None, 2, all), [true, true, false, true]);
    let channel = ChatPeerKind::Supergroup {
        group_id: 5,
        is_channel: true,
    };
    assert_eq!(waits(Some(channel), 2, all), [false, false, false, true]);
    let saved = ChatPeerKind::Private { user_id: ME };
    assert_eq!(waits(Some(saved), 2, all), [true, false, false, true]);
}

#[test]
fn the_time_over_the_users_own_large_emoji_is_always_seen() {
    let emoji = |sender| MessageEntry::plain(1, TdMessageSender::User(sender), "👍", 0);
    assert_eq!(waits(None, 2, [&emoji(ME), &emoji(ALICE)]), [false, true]);
}
