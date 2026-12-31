use std::{path::PathBuf, sync::mpsc::channel};

use tgrs_app::{bridge::BackendEvent, session::Action};
use tgrs_core::model::{
    Media, MediaFile, MediaKind, MessageEntry, StickerEntry, StickerSetEntry, TdMessageSender,
};

use super::*;
use crate::app::test_support::DemoApp;

/// Two pixels that are red, then blue, each for 50 ms.
const GIF: &[u8] = b"GIF89a\x02\0\x01\0\x81\0\0\xff\0\0\0\0\0\0\0\0\0\0\0!\xff\x0bNETSCAPE2.0\
    \x03\x01\0\0\0!\xf9\x04\0\x05\0\0\0,\0\0\0\0\x02\0\x01\0\0\x08\x05\0\x01\0\x08\x08\0!\xf9\x04\
    \x01\x05\0\x02\0,\0\0\0\0\x02\0\x01\0\x81\0\0\xff\0\0\0\0\0\0\0\0\0\x08\x05\0\x01\0\x08\x08\0;";

/// How many pictures are played.
fn played(app: &DemoApp) -> usize {
    let moving = app.runtime.state.moving.as_ref().unwrap();
    moving.drawn.borrow().len()
}

#[test]
fn a_gif_is_played_as_long_as_it_is_seen() {
    let dir = tempfile::tempdir().unwrap();
    let path: PathBuf = dir.path().join("cat");
    std::fs::write(&path, GIF).unwrap();
    let media = Media {
        kind: MediaKind::Animation,
        file: MediaFile {
            id: 900,
            size: GIF.len() as i64,
            ..MediaFile::default()
        },
        width: 200,
        height: 100,
        ..Media::default()
    };
    let gif = MessageEntry::with_media(900, TdMessageSender::User(101), media, 1_797_314_300);
    for look in ["", "base = 'tdesktop'"] {
        let mut app = DemoApp::showing(look, vec![gif.clone()]);
        let (sender, woken) = channel();
        let wake = move || {
            // Nobody waits any more
            let _ = sender.send(());
        };
        app.runtime.state.moving = Some(Pictures::new(Arc::new(wake)));
        app.backend_says(BackendEvent::FileReady {
            file_id: 900,
            path: path.clone(),
        });
        assert_eq!(played(&app), 1, "it waits for its first frame");
        woken.recv().unwrap();
        app.settle();
        assert_eq!(played(&app), 1, "it takes the place of the still picture");
        {
            let moving = app.runtime.state.moving.as_ref().unwrap();
            let drawn = moving.drawn.borrow();
            assert!(drawn[0].screen().began.load(Ordering::Acquire));
            assert!(!moving.began(), "the window was drawn since");
        }
        app.click("UI Design Notes");
        assert_eq!(played(&app), 0, "nobody sees it");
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
    let mut app = DemoApp::in_chat("Alice");
    app.runtime.state.moving = Some(Pictures::new(Arc::new(|| ())));
    app.click("emoji");
    app.backend_says(BackendEvent::StickerSetsLoaded(vec![set]));
    app.click("Stickers");
    for file_id in 1..=COUNT {
        let path = dir.path().join(file_id.to_string());
        std::fs::write(&path, GIF).unwrap();
        let ready = BackendEvent::FileReady { file_id, path };
        if file_id < COUNT {
            app.runtime.state.dispatch(Action::Backend(ready));
        } else {
            app.backend_says(ready);
        }
    }
    // Four beside each other, in 320 pixels, and some that are built ahead
    let played = played(&app);
    assert!((16..COUNT as usize).contains(&played), "{played}");
}
