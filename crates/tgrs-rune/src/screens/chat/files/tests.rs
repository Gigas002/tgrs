use tgrs_app::bridge::{BackendCommand, BackendEvent};
use tgrs_core::model::{
    FileProgress, Media, MediaFile, MediaKind, MessageContentType, MessageEntry, Sound,
    TdMessageSender, TextSpan, TransferPurpose,
};

use crate::app::test_support::DemoApp;

const ALICE: i64 = 101;

fn sent(media: Media) -> Vec<MessageEntry> {
    let file = MediaFile {
        id: 90,
        size: 1_300_000,
        ..media.file
    };
    let media = Media { file, ..media };
    let sender = TdMessageSender::User(ALICE);
    vec![MessageEntry::with_media(90, sender, media, 1_797_314_300)]
}

fn document(name: &str) -> Vec<MessageEntry> {
    sent(Media {
        kind: MediaKind::Document,
        file_name: name.to_owned(),
        ..Media::default()
    })
}

/// The numbers are those of `msgFileLayout`, `msgPadding` and `msgMargin` in `chat.style`.
#[test]
fn a_file_is_a_circle_with_its_name_and_its_size() {
    let mut app = DemoApp::showing("base = 'tdesktop'", document("report.pdf"));
    let left = app.rect_of("header")[0] + 16.0;
    let [x, y, width, height] = app.rect_of("file-90");
    // 12 from the edge of a bubble 268 wide, whose padding is 11
    assert_eq!((x, width, height), (left + 12.0, 268.0 - 12.0 - 11.0, 44.0));
    let (name, size) = (app.rect("report.pdf"), app.rect("1.2 MB"));
    assert_eq!((name[0], name[1]), (left + 67.0, y + 4.0));
    assert_eq!((size[0], size[1]), (left + 67.0, y + 26.0));
    // The time is beside the size, msgDateDelta lower
    let elements = app.runtime.elements().into_iter();
    let mut times = elements.filter(|element| element.key.as_deref() == Some("meta"));
    let time = times.next_back().unwrap().rect;
    assert_eq!(time[1] + time[3], y + height);
    assert_eq!(time[0] + time[2], x + width);
    app.hides("📄");
    app.sent();
    app.click("report.pdf");
    let asked = app.sent();
    let opens = |command: &BackendCommand| matches!(command, BackendCommand::OpenMedia(90));
    assert!(asked.iter().any(opens), "{asked:?}");

    let app = DemoApp::showing("", document("report.pdf"));
    app.shows(&["File · report.pdf (1.2 MiB)", "📄 report.pdf (1.2 MiB)"]);
}

/// Regression: the file opened, and the text was marked.
#[test]
fn a_press_selects_while_messages_are_selected() {
    for theme in ["", "base = 'tdesktop'"] {
        let mut app = DemoApp::showing(theme, document("report.pdf"));
        app.right_click("Notice how short");
        app.click("Select");
        app.sent();
        app.click("report.pdf");
        assert_eq!(app.sent(), []);
        app.click("render cleanly");
        let timeline = &app.runtime.state.session.timeline;
        assert_eq!(timeline.selected_ids(), [4, 5, 90], "{theme}");
        assert!(timeline.text_selection.is_none());
    }
}

#[test]
fn a_long_name_ends_as_the_file_does() {
    let name = "a name of a file ".repeat(9) + "that ends.pdf";
    let app = DemoApp::showing("base = 'tdesktop'", document(&name));
    let elements = app.runtime.elements().into_iter();
    let shown = elements.filter_map(|element| element.text);
    let shown: Vec<_> = shown.filter(|text| text.contains("that ends")).collect();
    let [shown] = shown.as_slice() else {
        panic!("{shown:?}");
    };
    assert!(shown.starts_with("a name of") && shown.ends_with("ends.pdf"));
    assert!(shown.contains('…') && shown.len() < name.len());
    // All of the bubble, msgMaxWidth, is for it
    let [x, _, width, _] = app.rect(shown);
    let end = app.rect_of("header")[0] + 16.0 + 430.0 - 11.0;
    assert!((end - 12.0..=end + 1.0).contains(&(x + width)));
}

/// The numbers are those of `msgFileLayoutGrouped` and `GroupedMedia::groupedPadding`.
#[test]
fn files_sent_together_stand_under_each_other_with_their_texts() {
    let file = |id: i64, caption: &str| {
        let media = Media {
            kind: MediaKind::Document,
            file: MediaFile {
                id: id as i32,
                size: 1_300_000,
                ..MediaFile::default()
            },
            file_name: format!("{id}.pdf"),
            ..Media::default()
        };
        let mut content = vec![vec![TextSpan::plain(media.summary())]];
        if !caption.is_empty() {
            content.push(vec![TextSpan::plain(caption)]);
        }
        let is = MessageContentType::Media(media);
        let (alice, none, at) = (TdMessageSender::User(ALICE), Vec::new(), 1_797_314_300);
        MessageEntry::from_parts(
            id, alice, content, is, None, None, at, false, false, none, true,
        )
        .with_media_album_id(Some(7))
    };
    let album = vec![file(91, ""), file(92, "The second"), file(93, "The third")];
    let mut app = DemoApp::showing("base = 'tdesktop'", album.clone());
    let tops = ["file-91", "file-92", "file-93"].map(|file| app.rect_of(file)[1]);
    let [first, second, third] = tops;
    // 5 over and under each, and 18 for the line of a text
    let (one, other) = (app.rect("The second"), app.rect("The third"));
    assert_eq!(second - first, 44.0 + 10.0);
    assert_eq!((one[1], third), (second + 49.0, second + 49.0 + 18.0 + 5.0));
    assert_eq!(other[1], third + 49.0);
    // The time is as far from the bottom of the bubble as without files: msgPadding, and
    // msgDateDelta lower
    let bottom = app.rect_of("composer")[1] - 8.0 - 2.0;
    let elements = app.runtime.elements().into_iter();
    let mut times = elements.filter(|element| element.text.as_deref() == Some("05:58"));
    let time = times.next_back().unwrap().rect;
    assert_eq!(time[1] + time[3], bottom - 8.0 + 5.0);
    assert_eq!(other[1] + 18.0, bottom - 8.0 - 3.0);

    // Each opens its own, and is selected from as any text
    app.sent();
    app.click("93.pdf");
    let asked = app.sent();
    let opens = |command: &BackendCommand| matches!(command, BackendCommand::OpenMedia(93));
    assert!(asked.iter().any(opens), "{asked:?}");
    let [left, top, width, height] = app.rect("The second");
    let y = top + height / 2.0;
    app.drag((left + 1.0, y), (left + width - 1.0, y));
    let selected = &app.runtime.state.session.timeline.text_selection;
    assert_eq!(selected.as_ref().map(|text| text.message_id), Some(92));

    let app = DemoApp::showing("", album);
    app.hides("93.pdf");
}

/// Regression: the time took as much of the width from the waveform as from the line it is on.
#[test]
fn a_voice_message_is_as_wide_as_its_bars() {
    let voice = sent(Media {
        kind: MediaKind::Voice,
        duration_secs: 12,
        sound: Sound::voice(&[0x5a; 63]).known(),
        ..Media::default()
    });
    let app = DemoApp::showing("base = 'tdesktop'", voice);
    // 100 bars, 2 and 1 after each but the last, beside 1 + 44 + 11
    assert_eq!(app.rect_of("file-90")[2], 55.0 + 299.0);
    app.shows(&["00:12, 1.2 MB"]);
    app.hides("Voice message");
}

/// The numbers are those of `mediaUnreadSize`, `mediaUnreadSkip` and `mediaUnreadTop`.
#[test]
fn a_dot_is_after_the_length_of_a_voice_message_nobody_has_played() {
    let shown = |is_unheard| {
        let voice = Media {
            kind: MediaKind::Voice,
            duration_secs: 12,
            ..Media::default()
        };
        let messages = sent(voice).into_iter();
        let messages = messages.map(|message| message.with_unheard(is_unheard));
        DemoApp::showing("base = 'tdesktop'", messages.collect())
    };
    let app = shown(true);
    let note = app.rect("00:12, 1.2 MB");
    let dot = app.rect_of("unheard");
    assert_eq!((dot[2], dot[3]), (7.0, 7.0));
    assert_eq!(dot[0], note[0] + note[2] + 5.0);
    assert!((dot[1] - note[1] - 6.0).abs() < 0.5, "{dot:?} {note:?}");
    let elements = shown(false).runtime.elements();
    let dots = elements
        .iter()
        .filter(|e| e.key.as_deref() == Some("unheard"));
    assert_eq!(dots.count(), 0);
}

/// The numbers are those of `msgFileRadialLine` and `historyAudioRadialLine` in `chat.style`.
#[test]
fn a_ring_shows_how_much_of_a_file_is_loaded_and_a_press_stops_that() {
    let progress = |downloaded_size: i64| FileProgress {
        file_id: 90,
        downloaded_size,
        size: 1_300_000,
        expected_size: 1_300_000,
        local_path: String::new(),
        is_downloading_completed: false,
    };
    let changed = || BackendEvent::StoreUpdated {
        sidebar: false,
        timeline: true,
    };
    let loading = |theme: &str, kind: MediaKind| {
        let media = Media {
            kind,
            file_name: "report.pdf".to_owned(),
            ..Media::default()
        };
        let messages = sent(media);
        let media = messages[0].media().cloned().unwrap();
        let mut app = DemoApp::showing(theme, messages);
        let store = &app.runtime.state.session.store;
        store.start_transfer(&media, TransferPurpose::Open);
        store.apply_file_progress(&progress(650_000));
        app.backend_says(changed());
        app
    };
    // The middle of each and how wide it is: as it turns, its box is up to half as large again
    let rings = |app: &DemoApp| {
        let elements = app.runtime.elements().into_iter();
        let rings = elements.filter(|element| element.role == "progressbar");
        let middle = |[x, y, width, height]: [f32; 4]| [x + width / 2.0, y + height / 2.0, width];
        rings.map(|ring| middle(ring.rect)).collect::<Vec<_>>()
    };
    let is_at = |rings: Vec<[f32; 3]>, [x, y]: [f32; 2], size: f32| {
        let [[left, top, width]] = rings[..] else {
            panic!("{rings:?}");
        };
        assert!((left - x).abs() < 0.1 && (top - y).abs() < 0.1, "{rings:?}");
        assert!((size - 0.1..size * 1.5).contains(&width), "{rings:?}");
    };
    let mut app = loading("base = 'tdesktop'", MediaKind::Document);
    let [x, y, ..] = app.rect_of("file-90");
    is_at(rings(&app), [x + 22.0, y + 22.0], 41.0);
    app.shows(&["0.6 / 1.2 MB"]);
    // The same ring goes on when there is more, for it to grow from where it was
    let ring = app.runtime.state.loaded[&90].clone();
    assert_eq!(ring.get(), 0.5);
    let store = &app.runtime.state.session.store;
    store.apply_file_progress(&progress(975_000));
    app.backend_says(changed());
    assert_eq!(ring.get(), 0.75);
    app.sent();
    app.click("report.pdf");
    assert_eq!(app.sent(), [BackendCommand::CancelTransfer(90)]);

    // A song can be played meanwhile: the ring is in the smaller circle
    let app = loading("base = 'tdesktop'", MediaKind::Audio);
    let [x, y, ..] = app.rect_of("file-90");
    is_at(rings(&app), [x + 38.0, y + 38.0], 18.0);

    let mut app = loading("", MediaKind::Document);
    assert_eq!(rings(&app).len(), 0);
    app.sent();
    app.click("File · report.pdf (1.2 MiB)");
    assert_eq!(app.sent(), [BackendCommand::OpenMedia(90)]);
}
