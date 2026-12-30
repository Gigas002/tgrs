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

    // Export back to .tdesktop-theme ZIP and re-import purely without touching disk.
    let zip_bytes = export_theme_toml_to_tdesktop_zip(
        &toml,
        Some(ThemeWallpaper {
            file_name: "background.png".to_owned(),
            bytes: vec![1, 2, 3, 4],
            tiled: false,
        }),
    )
    .unwrap();
    let (reimported_toml, wp) = import_tdesktop_bytes(&zip_bytes).unwrap();
    let wp = wp.expect("wallpaper returned");
    assert_eq!(wp.file_name, "background.png");
    assert_eq!(wp.bytes, vec![1, 2, 3, 4]);
    let orig_colors = parse_tgrs_theme_colors(&toml);
    let re_colors = parse_tgrs_theme_colors(&reimported_toml);
    assert_eq!(re_colors, orig_colors);

    // Empty ZIP archive (EOCD only) is detected as ZIP missing colors.tdesktop-theme.
    let empty_zip = [
        b'P', b'K', 5, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ];
    assert!(matches!(
        import_tdesktop_bytes(&empty_zip),
        Err(ThemeError::MissingColorsFile)
    ));
}

#[test]
fn escapes_toml_background_path_and_parses_bom_and_header_comments() {
    let toml = tdesktop_palette_to_theme_toml(
        "windowBg: #17212b;\n",
        Some(("evil\\n[colors]\n\"surface.bg\" = \"#ffffff\".png", false)),
    )
    .unwrap();
    // No injected newline or section header can break out of the TOML string literal.
    let bg_section = toml.split("[background]").nth(1).unwrap();
    assert!(!bg_section.contains("\n[colors]"));
    assert!(bg_section.contains("\\\\n"));

    let parsed = parse_tgrs_theme_colors(
        "\u{feff}[colors] # header comment\n\"surface.window\" = \"#17212b\" # inline comment\n",
    );
    assert_eq!(
        parsed.get("surface.window").map(String::as_str),
        Some("#17212b")
    );
}
