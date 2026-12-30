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
