use super::*;

#[test]
fn a_preview_is_one_line_of_its_length() {
    assert_eq!(one_line("  hello\nthere\n\n you ", 32), "hello there you");
    assert_eq!(one_line("hello\nthere", 8), "hello t…");
    assert_eq!(one_line("日本語", 3), "日本語");
    assert_eq!(one_line(" \n", 3), "");
}

/// Windows keeps no time zones that jiff can read, and jiff falls back to UTC without them.
#[test]
fn time_zones_are_known_on_every_system() {
    let zone = jiff::tz::db().get("Asia/Baku");
    assert!(zone.is_ok(), "{zone:?}");
}

#[test]
fn format_size_and_search_date_and_one_line_handle_edge_cases() {
    // Regression: `format_size(-5)` returned `"-5 B"`, `parse_search_tokens` truncated
    // post-2038 dates to negative i32, and `one_line("abc", 0)` returned `"…"`.
    assert_eq!(format_size(-5), "0 B");
    let (_, _, min_date, _) = parse_search_tokens("after:2050-01-01");
    assert_eq!(min_date, None);
    assert_eq!(one_line("abc", 0), "");
}

/// Regression: a song was called by its file, or, with the TDLib backend, saved under its title
/// without an extension.
#[test]
fn a_song_is_called_by_its_title_and_saved_by_its_file_name() {
    assert_eq!(Sound::song("", "Title").title, "Title");
    assert_eq!(Sound::song("Performer", "").title, "Performer");
    assert_eq!(Sound::song("", "").known(), None);
    let song = Media {
        kind: MediaKind::Audio,
        file_name: "01.flac".to_owned(),
        sound: Sound::song("Performer", "Title").known(),
        duration_secs: 192,
        ..Media::default()
    };
    assert_eq!(song.name(), "Performer – Title");
    assert_eq!(song.summary(), "🎵 Performer – Title (3:12)");
    assert_eq!(song.suggested_file_name(), "01.flac");
    let untagged = Media {
        sound: None,
        ..song
    };
    assert_eq!(untagged.name(), "01.flac");
}

#[test]
fn a_waveform_is_unpacked_from_its_bits() {
    let of = |packed: &[u8]| Sound::voice(packed).waveform;
    // 1, 2, 3 .. 8 and 31, 0, 31 with a rest of a bit
    assert_eq!(
        of(&[0x41, 0x0c, 0x52, 0xcc, 0x41]),
        [1, 2, 3, 4, 5, 6, 7, 8]
    );
    assert_eq!(of(&[0x1f, 0x7c]), [31, 0, 31]);
    assert_eq!(of(&[]), [0; 0]);
    assert_eq!(Sound::voice(&[]).known(), None);
}

#[test]
fn downloaded_path_is_pure_metadata_without_filesystem_io() {
    let file = MediaFile {
        id: 7,
        local_path: "/nonexistent/virtual/photo.jpg".to_owned(),
        is_downloaded: true,
        size: 128,
    };
    assert_eq!(
        file.downloaded_path(),
        Some("/nonexistent/virtual/photo.jpg")
    );
    let incomplete = MediaFile {
        is_downloaded: false,
        ..file
    };
    assert_eq!(incomplete.downloaded_path(), None);
}

#[test]
fn only_what_is_played_can_be_unheard() {
    let message = |kind| {
        let media = Media {
            kind,
            ..Media::default()
        };
        MessageEntry::with_media(1, TdMessageSender::User(1), media, 0).with_unheard(true)
    };
    let mut voice = message(MediaKind::Voice);
    assert!(voice.is_unheard());
    assert!(message(MediaKind::VideoNote).is_unheard());
    assert!(!message(MediaKind::Photo).is_unheard());
    assert!(voice.hear(), "it wasn't known that it is heard");
    assert!(!voice.is_unheard());
    assert!(!voice.hear());
}
