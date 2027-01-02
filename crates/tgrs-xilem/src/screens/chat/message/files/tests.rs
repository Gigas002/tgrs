use tgrs_app::{bridge::BackendCommand, session::Action};
use tgrs_client::model::{
    FileProgress, Media, MediaFile, MediaKind, MessageContentType, MessageEntry, Sound,
    TdMessageSender, TextSpan, TransferPurpose,
};
use xilem::masonry::kurbo::Rect;

use crate::{state::XEvent, test_support::Window};

const TDESKTOP: &str = "base = 'tdesktop'";
/// The left edge of a bubble with it, and the bottom of the last one.
const CORNER: (f64, f64) = (316.0, 800.0 - 46.0 - 8.0 - 2.0);

fn sent(media: Media) -> MessageEntry {
    let file = MediaFile {
        id: 90,
        size: 1_300_000,
        ..media.file
    };
    let media = Media { file, ..media };
    MessageEntry::with_media(90, TdMessageSender::User(101), media, 1_797_314_300)
}

fn document(name: &str) -> MessageEntry {
    sent(Media {
        kind: MediaKind::Document,
        file_name: name.to_owned(),
        ..Media::default()
    })
}

/// The numbers are those of `msgFileLayout`, `msgPadding` and `msgMargin` in `chat.style`.
#[test]
fn a_file_is_a_circle_with_its_name_and_its_size() {
    let mut window = Window::showing(TDESKTOP, document("report.pdf"));
    let (left, bottom) = CORNER;
    // 12 from the edge of a bubble 268 wide, whose padding is 11
    let row = window.as_wide_as(268.0 - 12.0 - 11.0).unwrap();
    assert_eq!((row.x0, row.y0), (left + 12.0, bottom - 8.0 - 44.0));
    let place = |text: &str| window.place(text).unwrap();
    let (name, size) = (place("report.pdf"), place("1.2 MB"));
    assert_eq!((name.x0, name.y0), (left + 67.0, row.y0 + 4.0));
    assert_eq!((size.x0, size.y0), (left + 67.0, row.y0 + 26.0));
    // msgDateDelta further than what else is in the bubble
    let texts = window.texts();
    let at_bottom = |at: &Rect| at.y1 == bottom - 8.0 + 5.0;
    let time = texts.iter().find(|(_, at)| at_bottom(at));
    let (_, time) = time.unwrap_or_else(|| panic!("{texts:?}"));
    assert_eq!(time.x1, row.x1 + 2.0);
    window.clicks("report.pdf");
    let asked = window.asked();
    let opens = |command: &BackendCommand| matches!(command, BackendCommand::OpenMedia(_));
    assert!(asked.iter().any(opens), "{asked:?}");

    let window = Window::showing("", document("report.pdf"));
    assert!(window.place("📄 report.pdf (1.2 MiB)").is_some());
}

/// Regression: the file opened, and the text was marked.
#[test]
fn a_press_selects_while_messages_are_selected() {
    for theme in ["", TDESKTOP] {
        let mut window = Window::showing(theme, document("report.pdf"));
        window.act(Action::ToggleSelect(5));
        window.asked();
        window.clicks("report.pdf");
        assert_eq!(window.asked(), []);
        window.clicks("Notice how short");
        let timeline = &window.state.session.timeline;
        assert_eq!(timeline.selected_ids(), [4, 5, 90], "{theme}");
        assert!(timeline.text_selection.is_none());
    }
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
        let (alice, none, at) = (TdMessageSender::User(101), Vec::new(), 1_797_314_300);
        MessageEntry::from_parts(
            id, alice, content, is, None, None, at, false, false, none, true,
        )
        .with_media_album_id(Some(7))
    };
    let album = vec![file(91, ""), file(92, "The second"), file(93, "The third")];
    let mut window = Window::showing_all(TDESKTOP, album);
    let top = |text: &str| window.place(text).unwrap().y0;
    // 5 over and under each circle, 44 high, and 18 for the line of a text; the names are 4 lower
    assert_eq!(top("92.pdf") - top("91.pdf"), 44.0 + 10.0);
    assert_eq!(top("The second") - top("92.pdf"), 49.0 - 4.0);
    assert_eq!(top("93.pdf") - top("The second"), 18.0 + 5.0 + 4.0);
    assert_eq!(top("The third") - top("93.pdf"), 49.0 - 4.0);
    // The last text is a little higher, and the time where it is without files
    let (_, bottom) = CORNER;
    assert_eq!(top("The third") + 18.0, bottom - 8.0 - 3.0);
    let texts = window.texts();
    let is_time = |at: &Rect| at.y1 == bottom - 8.0 + 5.0;
    assert!(texts.iter().any(|(_, at)| is_time(at)), "{texts:?}");

    window.clicks("93.pdf");
    let asked = window.asked();
    let opens = |command: &BackendCommand| matches!(command, BackendCommand::OpenMedia(93));
    assert!(asked.iter().any(opens), "{asked:?}");
}

#[test]
fn a_long_name_takes_all_of_the_bubble() {
    let name = "a name of a file ".repeat(9) + "that ends.pdf";
    let window = Window::showing(TDESKTOP, document(&name));
    // msgMaxWidth without msgPadding
    let row = window.as_wide_as(430.0 - 23.0).unwrap();
    let name = window.place(&name).unwrap();
    assert_eq!((name.x0, name.x1), (row.x0 + 55.0, row.x1));
}

#[test]
fn a_voice_message_is_as_wide_as_its_bars() {
    let voice = sent(Media {
        kind: MediaKind::Voice,
        duration_secs: 12,
        sound: Sound::voice(&[0x5a; 63]).known(),
        ..Media::default()
    });
    let window = Window::showing(TDESKTOP, voice);
    // 100 bars, 2 and 1 after each but the last, beside 44 + 11
    let row = window.as_wide_as(55.0 + 299.0).unwrap();
    let note = window.place("00:12, 1.2 MB").unwrap();
    assert_eq!((note.x0, note.y0), (row.x0 + 55.0, row.y0 + 26.0));
}

/// The numbers are those of `mediaUnreadSize`, `mediaUnreadSkip` and `mediaUnreadTop`.
#[test]
fn a_dot_is_after_the_length_of_a_voice_message_nobody_has_played() {
    let shown = |is_unheard| {
        let voice = sent(Media {
            kind: MediaKind::Voice,
            duration_secs: 12,
            ..Media::default()
        });
        let window = Window::showing(TDESKTOP, voice.with_unheard(is_unheard));
        let note = window.place("00:12, 1.2 MB").unwrap();
        let mut dots = window.all_as_wide_as(7.0).into_iter();
        (note, dots.rfind(|dot| dot.x0 > note.x0))
    };
    let (note, dot) = shown(true);
    let dot = dot.unwrap();
    assert_eq!((dot.x0, dot.height()), (note.x1 + 5.0, 7.0));
    assert!((dot.y0 - note.y0 - 6.0).abs() < 0.5, "{dot:?} {note:?}");
    assert_eq!(shown(false).1, None);
}

/// The numbers are those of `msgFileRadialLine` and `historyAudioRadialLine` in `chat.style`.
#[test]
fn a_ring_shows_how_much_of_a_file_is_loaded_and_a_press_stops_that() {
    let loading = |theme: &str, kind: MediaKind| {
        let message = sent(Media {
            kind,
            file_name: "report.pdf".to_owned(),
            ..Media::default()
        });
        let media = message.media().cloned().unwrap();
        let mut window = Window::showing(theme, message);
        let store = &window.state.session.store;
        store.start_transfer(&media, TransferPurpose::Open);
        store.apply_file_progress(&FileProgress {
            file_id: 90,
            downloaded_size: 650_000,
            size: 1_300_000,
            expected_size: 1_300_000,
            local_path: String::new(),
            is_downloading_completed: false,
        });
        window.act(Action::MessageRelease);
        window.asked();
        window
    };
    let mut window = loading(TDESKTOP, MediaKind::Document);
    let (left, bottom) = CORNER;
    let (left, top) = (left + 12.0, bottom - 8.0 - 44.0);
    // What is in a circle that begins there
    let turns = |window: &mut Window, x: f64, y: f64, size: f64| {
        let corner = (left + x, top + y);
        let place = Rect::from_origin_size(corner, (size, size));
        let before = window.row(place);
        window.waits(500);
        window.row(place) != before
    };
    assert!(turns(&mut window, 0.0, 0.0, 44.0));
    assert!(window.place("0.6 / 1.2 MB").is_some());
    // It stands still where the desktop asks for that, whatever theme comes
    window.hears(XEvent::LessMotion(true));
    window.theme_is(TDESKTOP);
    window.waits(500);
    assert!(!turns(&mut window, 0.0, 0.0, 44.0));
    window.hears(XEvent::LessMotion(false));
    assert!(turns(&mut window, 0.0, 0.0, 44.0));
    window.clicks("report.pdf");
    assert_eq!(window.asked(), [BackendCommand::CancelTransfer(90)]);

    // A song can be played meanwhile: the ring is in the smaller circle
    let mut window = loading(TDESKTOP, MediaKind::Audio);
    assert!(!turns(&mut window, 0.0, 0.0, 44.0));
    assert!(turns(&mut window, 28.0, 28.0, 20.0));

    let mut window = loading("", MediaKind::Document);
    window.clicks("File · report.pdf (1.2 MiB)");
    assert_eq!(window.asked(), [BackendCommand::OpenMedia(90)]);
}
