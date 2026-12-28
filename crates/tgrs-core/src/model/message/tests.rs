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
