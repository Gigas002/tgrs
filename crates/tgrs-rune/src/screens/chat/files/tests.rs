use tgrs_app::bridge::BackendCommand;
use tgrs_core::model::{Media, MediaFile, MediaKind, MessageEntry, Sound, TdMessageSender};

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
    let [x, y, width, height] = app.rect_of("file");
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
    assert_eq!(app.rect_of("file")[2], 55.0 + 299.0);
    app.shows(&["00:12, 1.2 MB"]);
    app.hides("Voice message");
}
