use std::sync::Arc;

use tgrs_app::{
    bridge::BackendEvent,
    player::Spot,
    session::{Action, composer::PickerTab},
};
use tgrs_client::model::{MediaFile, StickerEntry, StickerSetEntry};

use super::*;
use crate::test_support::Window;

/// Two pixels that are red, then blue, each for 50 ms.
const GIF: &[u8] = b"GIF89a\x02\0\x01\0\x81\0\0\xff\0\0\0\0\0\0\0\0\0\0\0!\xff\x0bNETSCAPE2.0\
    \x03\x01\0\0\0!\xf9\x04\0\x05\0\0\0,\0\0\0\0\x02\0\x01\0\0\x08\x05\0\x01\0\x08\x08\0!\xf9\x04\
    \x01\x05\0\x02\0,\0\0\0\0\x02\0\x01\0\x81\0\0\xff\0\0\0\0\0\0\0\0\0\x08\x05\0\x01\0\x08\x08\0;";

#[tokio::test]
async fn each_frame_is_told_of() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("cat");
    std::fs::write(&path, GIF).unwrap();
    let playing = stage().play(&path, (2, 1), Spot::Chat);
    let mut frames = playing.screen().frames();
    for _ in 0..2 {
        frames.changed().await.unwrap();
        let frame = frames.borrow_and_update().clone().expect("a frame");
        assert_eq!((frame.image.width, frame.image.height), (2, 1));
    }
}

#[test]
fn only_the_stickers_in_view_are_played() {
    /// More of them than the panel is high.
    const COUNT: i32 = 60;

    let dir = tempfile::tempdir().unwrap();
    let sticker = |id: i32| StickerEntry {
        id: id.into(),
        file_id: id,
        emoji: id.to_string(),
        moving: Some(MediaFile {
            id,
            ..MediaFile::default()
        }),
        ..StickerEntry::default()
    };
    let set = StickerSetEntry {
        id: 1,
        title: "Moving".to_owned(),
        size: COUNT as usize,
        stickers: (1..=COUNT).map(sticker).collect(),
    };
    let mut window = Window::with_chats();
    window.clicks("Alice");
    window.has_no_backend();
    window.act(Action::TogglePicker);
    window.act(Action::SetPickerTab(PickerTab::Stickers));
    let sets = BackendEvent::StickerSetsLoaded(vec![set]);
    window.act(Action::Backend(sets));
    for file_id in 1..=COUNT {
        let path = dir.path().join(file_id.to_string());
        std::fs::write(&path, GIF).unwrap();
        let ready = Action::Backend(BackendEvent::FileReady { file_id, path });
        window.state.dispatch(ready);
    }
    window.act(Action::TimePassed);
    let played = window.state.moving.playing();
    assert!((16..COUNT as usize).contains(&played), "{played}");

    window.act(Action::TogglePicker);
    window.act(Action::TimePassed);
    assert_eq!(window.state.moving.playing(), 0, "nobody sees them");
}

#[test]
fn the_event_loop_tells_of_the_window() {
    let seen = Arc::new(Seen::default());
    assert!(seen.is_active());
    seen.set_active(false);
    seen.set_scale(1.5);
    assert_eq!((seen.is_active(), seen.scale()), (false, 1.5));
}
