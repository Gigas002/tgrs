use super::*;

#[test]
fn bidirectional_palette_and_zip_conversion_round_trips_core_tokens() {
    let sample_palette = r"
        sideBarBg: #0e1621;
        windowBg: #17212b;
        windowFg: #f5f5f5;
        windowBgActive: #5288c1;
        msgInBg: #182533;
        msgOutBg: #2b5278;
        historyPeer1NameFg: #fb6169;
    ";
    let toml =
        tdesktop_palette_to_theme_toml(sample_palette, Some(("background.png", false))).unwrap();
    assert!(toml.contains("\"surface.bg\" = \"#0e1621\""));
    assert!(toml.contains("\"surface.window\" = \"#17212b\""));
    assert!(toml.contains("\"message.outBg\" = \"#2b5278\""));
    assert!(toml.contains("image = \"background.png\""));
    assert!(toml.contains("fit = \"cover\""));

    // Export back to .tdesktop-theme ZIP and re-import into a temp directory.
    let zip_bytes = export_theme_toml_to_tdesktop_zip(
        &toml,
        Some(ThemeWallpaper {
            file_name: "background.png".to_owned(),
            bytes: vec![1, 2, 3, 4],
            tiled: false,
        }),
    )
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let (reimported_toml, wp_name) = import_tdesktop_bytes(&zip_bytes, Some(dir.path())).unwrap();
    assert_eq!(wp_name.as_deref(), Some("background.png"));
    assert!(dir.path().join("background.png").exists());
    let orig_colors = parse_tgrs_theme_colors(&toml);
    let re_colors = parse_tgrs_theme_colors(&reimported_toml);
    assert_eq!(re_colors, orig_colors);
}
