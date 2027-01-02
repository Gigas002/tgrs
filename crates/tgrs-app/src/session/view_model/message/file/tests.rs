use tgrs_core::model::{MediaFile, Sound};

use super::*;
use crate::session::test_support::Harness;

fn media(kind: MediaKind) -> Media {
    Media {
        kind,
        file: MediaFile {
            size: 1_258_292,
            ..MediaFile::default()
        },
        file_name: "report.pdf".to_owned(),
        duration_secs: 201,
        ..Media::default()
    }
}

fn row(kind: MediaKind, is_here: bool) -> FileVm {
    FileVm::new(&media(kind), [is_here, false], Amounts::Long)
}

#[test]
fn a_document_tells_its_size_and_whether_it_is_here() {
    let there = row(MediaKind::Document, false);
    assert_eq!(there.icon, Icon::DownloadArrow);
    assert_eq!(there.name.as_deref(), Some("report.pdf"));
    assert_eq!((there.note.as_str(), there.press), ("1.2 MB", None));
    let here = row(MediaKind::Document, true);
    assert_eq!(
        (here.icon, here.note.as_str()),
        (Icon::FileFilled, "1.2 MB")
    );
}

#[test]
fn a_document_with_a_picture_tells_what_a_press_does() {
    let press = |is_here| {
        let media = media(MediaKind::Document);
        FileVm::new(&media, [is_here, true], Amounts::Long).press
    };
    assert_eq!(press(false), Some("Download"));
    assert_eq!(press(true), Some("Open With"));
    let song = media(MediaKind::Audio);
    let song = FileVm::new(&song, [false, true], Amounts::Long);
    assert_eq!(song.press, None);
}

#[test]
fn a_song_can_be_played_and_has_a_size_until_it_is_here() {
    let there = row(MediaKind::Audio, false);
    let arrow = Some(Icon::DownloadArrow);
    assert_eq!((there.icon, there.badge), (Icon::Play, arrow));
    assert_eq!(there.note, "03:21, 1.2 MB");
    let here = row(MediaKind::Audio, true);
    assert_eq!((here.icon, here.badge), (Icon::Play, None));
    assert_eq!(here.note, "03:21");
}

#[test]
fn a_cross_is_on_a_file_while_it_is_loaded() {
    let loading = |kind, has_picture| {
        let row = FileVm::new(&media(kind), [false, has_picture], Amounts::Long);
        let row = row.while_loading("0.5 / 1.2 MB".to_owned());
        assert_eq!((row.note.as_str(), row.here), ("0.5 / 1.2 MB", false));
        (row.icon, row.badge, row.press)
    };
    assert_eq!(
        loading(MediaKind::Document, false),
        (Icon::Close, None, None)
    );
    assert_eq!(
        loading(MediaKind::Document, true),
        (Icon::Close, None, Some("Cancel"))
    );
    // A song can be played before all of it is there
    assert_eq!(
        loading(MediaKind::Audio, false),
        (Icon::Play, Some(Icon::Close), None)
    );
}

#[test]
fn a_voice_message_has_a_waveform_and_no_name() {
    let voice = Media {
        sound: Sound::voice(&[0x1f, 0x7c]).known(),
        ..media(MediaKind::Voice)
    };
    let row = FileVm::new(&voice, [true, false], Amounts::Long);
    assert_eq!((row.name, row.waveform), (None, vec![31, 0, 31]));
    assert_eq!(row.badge, None);
}

#[test]
fn bars_are_as_high_as_their_sound_is_loud() {
    assert_eq!(bars(&[31, 0, 15], 100), [17.0, 3.0, 10.0]);
    assert_eq!(bars(&[], 100), [3.0; 100]);
    assert_eq!(bars(&[], 40), [3.0; 40]);
    assert_eq!(bars(&[0, 0], 0), [3.0]);
}

/// A few bars for many values show the loudest near them.
#[test]
fn few_bars_leave_nothing_loud_out() {
    let mut waveform = [0; 100];
    waveform[37] = 31;
    for count in 1..=100 {
        let bars = bars(&waveform, count);
        assert_eq!(bars.len(), count);
        let loud = bars.iter().filter(|bar| **bar == 17.0).count();
        assert_eq!(loud, 1, "{count}: {bars:?}");
    }
}

#[test]
fn a_long_name_keeps_its_beginning_and_its_end() {
    let of = |name: &str, most: usize| elided(name, |name| name.chars().count() <= most);
    assert_eq!(of("report.pdf", 10), "report.pdf");
    assert_eq!(of("report.pdf", 9), "repo….pdf");
    assert_eq!(of("report.pdf", 8), "repo…pdf");
    assert_eq!(of("отчёт.pdf", 4), "от…f");
    assert_eq!(of("report.pdf", 1), "…");
    assert_eq!(of("report.pdf", 0), "…");
}

#[test]
fn a_channel_forgets_after_a_week_who_has_played_what() {
    use tgrs_core::model::TdMessageSender::User;
    let h = Harness::new();
    let now = h.session.clock.now_unix() as i32;
    let voice = |sent| {
        let voice = MessageEntry::with_media(1, User(2), media(MediaKind::Voice), sent);
        voice.with_unheard(true)
    };
    const WEEK: i32 = 7 * 24 * 60 * 60;
    let (new, old) = (voice(now - WEEK + 1), voice(now - WEEK));
    let channel = -1_000_000_000_007;
    assert!(h.session.is_unheard(channel, &new));
    assert!(!h.session.is_unheard(channel, &old));
    assert!(h.session.is_unheard(-7, &old), "a basic group");
    assert!(h.session.is_unheard(7, &old));
    assert!(!h.session.is_unheard(7, &new.with_unheard(false)));
}
