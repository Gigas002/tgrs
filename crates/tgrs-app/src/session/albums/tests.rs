use std::time::Duration;

use tgrs_core::model::{Media, MediaKind, MessageEntry, TdMessageSender};

use crate::{
    bridge::{BackendCommand, BackendEvent},
    session::{Action, chat_list, test_support::Harness},
};

const SECOND: Duration = Duration::from_secs(1);

/// The message `id` in `album`.
pub(crate) fn of_album(id: i64, album: i64, kind: MediaKind) -> MessageEntry {
    let media = Media {
        kind,
        minithumbnail: Some(format!("{id}")),
        ..Media::default()
    };
    let message = MessageEntry::with_media(id, TdMessageSender::User(2), media, 0);
    message.with_media_album_id(Some(album))
}

/// A session that shows pictures in the chat list, and its first chat.
fn with_pictures() -> (Harness, i64) {
    let mut h = Harness::new();
    h.session.config.chat_list.media = chat_list::Media::Pictures;
    let chat_id = h.session.sidebar.chats[0].chat_id;
    (h, chat_id)
}

/// The chat ends with `message` now.
fn ends(h: &mut Harness, chat_id: i64, message: MessageEntry) {
    let mut chats = h.session.store.chats();
    chats.get_mut(&chat_id).unwrap().last_message = Some(message);
    drop(chats);
    h.act(Action::Backend(BackendEvent::StoreUpdated {
        sidebar: true,
        timeline: false,
    }));
}

/// Lets `time` pass, and which albums are asked for then.
fn asked(h: &mut Harness, time: Duration) -> Vec<(i64, i64)> {
    h.passes(time);
    if h.session.next_change() != Some(Duration::ZERO) {
        return Vec::new();
    }
    let asked = h.act(Action::TimePassed).commands.into_iter();
    let album = |command| match command {
        BackendCommand::LoadAlbum {
            chat_id,
            message_id,
        } => Some((chat_id, message_id)),
        _ => None,
    };
    asked.filter_map(album).collect()
}

fn known(h: &Harness, chat_id: i64) -> Vec<i64> {
    let chats = h.session.store.chats();
    let last = chats[&chat_id].last_message.as_ref().unwrap();
    let album = h.session.albums.of(chat_id, last).iter();
    album.map(MessageEntry::id).collect()
}

#[test]
fn the_rest_of_an_album_is_asked_for_once_it_has_come() {
    let (mut h, chat_id) = with_pictures();
    let part = |id| of_album(id, 7, MediaKind::Photo);
    h.act(Action::ChatsShown(0..3));
    for id in [901, 902] {
        ends(&mut h, chat_id, part(id));
        assert_eq!(asked(&mut h, SECOND / 4), []);
    }
    // What is known is shown
    assert_eq!(known(&h, chat_id), [901, 902]);
    assert_eq!(asked(&mut h, SECOND), [(chat_id, 902)]);
    let other = of_album(899, 6, MediaKind::Photo);
    let messages = vec![part(902), part(901), part(900), other];
    h.act(Action::Backend(BackendEvent::AlbumLoaded {
        chat_id,
        messages,
    }));
    assert_eq!(known(&h, chat_id), [900, 901, 902]);
    // Nothing new, or a message less
    ends(&mut h, chat_id, part(902));
    ends(&mut h, chat_id, part(901));
    assert_eq!(known(&h, chat_id), [900, 901]);
    assert_eq!(asked(&mut h, SECOND), []);
    // Another one
    ends(&mut h, chat_id, of_album(903, 8, MediaKind::Photo));
    assert!(known(&h, chat_id).is_empty());
    assert_eq!(asked(&mut h, SECOND), [(chat_id, 903)]);
}

#[test]
fn only_albums_with_pictures_in_view_are_asked_for() {
    let (mut h, chat_id) = with_pictures();
    ends(&mut h, chat_id, of_album(901, 7, MediaKind::Photo));
    assert_eq!(asked(&mut h, SECOND), [], "nothing is in view");
    h.act(Action::ChatsShown(1..3));
    assert_eq!(asked(&mut h, SECOND), [], "it isn't in view");
    let mut shown = h.session.chats_shown(0..3);
    let shown = shown.find(|action| matches!(action, Action::ChatsShown(_)));
    h.act(shown.expect("other rows are in view"));
    assert_eq!(asked(&mut h, SECOND), [(chat_id, 901)]);
    let mut again = h.session.chats_shown(0..3);
    assert!(!again.any(|action| matches!(action, Action::ChatsShown(_))));

    // Without a picture, and in a look without pictures
    let file = Media::default();
    let file = MessageEntry::with_media(902, TdMessageSender::User(2), file, 0);
    ends(&mut h, chat_id, file.with_media_album_id(Some(8)));
    assert_eq!(asked(&mut h, SECOND), []);
    h.session.config.chat_list.media = chat_list::Media::Emoji;
    ends(&mut h, chat_id, of_album(903, 9, MediaKind::Photo));
    assert_eq!(asked(&mut h, SECOND), []);
}
