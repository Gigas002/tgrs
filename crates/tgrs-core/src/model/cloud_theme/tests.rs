use super::*;

#[test]
fn parses_cloud_theme_editor_drafts() {
    let d = parse_cloud_theme_draft("Midnight Ocean #5288c1 #2b5278 dark").unwrap();
    assert_eq!(d.title, "Midnight Ocean");
    assert_eq!(format_rgb_hex(d.accent_color), "#5288c1");
    assert_eq!(format_rgb_hex(d.out_color), "#2b5278");
    assert!(d.is_dark);

    let d2 = parse_cloud_theme_draft("Daylight #2f6ea5 light").unwrap();
    assert_eq!(d2.title, "Daylight");
    assert_eq!(d2.accent_color, d2.out_color);
    assert!(!d2.is_dark);

    assert_eq!(parse_cloud_theme_draft("NoColor"), None);
    assert_eq!(parse_cloud_theme_draft("#5288c1"), None);
}

#[test]
fn cloud_theme_draft_preserves_dark_or_light_in_title() {
    // Regression: words like "Dark" or "Light" inside the title were stripped as mode flags.
    let d = parse_cloud_theme_draft("Solarized Dark #5288c1").unwrap();
    assert_eq!(d.title, "Solarized Dark");
    assert!(d.is_dark);
    let d2 = parse_cloud_theme_draft("Dark #5288c1 light").unwrap();
    assert_eq!(d2.title, "Dark");
    assert!(!d2.is_dark);
}
