use super::*;

#[test]
fn device_model_prefers_real_dmi_and_skips_oem_placeholders() {
    assert_eq!(
        format_device_model("tgrs-gpui", Some("ThinkPad X1 Carbon\n"), Some("archbox")),
        "tgrs-gpui (ThinkPad X1 Carbon)"
    );
    assert_eq!(
        format_device_model(
            "tgrs-xilem",
            Some("To Be Filled By O.E.M.\n"),
            Some("workstation\n")
        ),
        "tgrs-xilem (workstation)"
    );
    assert_eq!(
        format_device_model("tgrs-ratatui", Some("System Product Name"), Some("   ")),
        format!(
            "tgrs-ratatui ({} {})",
            std::env::consts::OS,
            std::env::consts::ARCH
        )
    );
}

#[test]
fn os_release_parser_reads_pretty_name() {
    let sample = "NAME=\"Arch Linux\"\nPRETTY_NAME=\"Arch Linux\"\nID=arch\n";
    assert_eq!(
        parse_os_release_pretty_name(sample),
        Some("Arch Linux".to_owned())
    );
    assert_eq!(parse_os_release_pretty_name("ID=linux\n"), None);
}

#[test]
fn tui_and_gui_sections_resolve_with_app_fallback() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = tmp.path().join("config.toml");
    std::fs::write(
        &cfg,
        r#"
[app]
mouse_support = false
show_status_bar = false
editor = "nano"

[tui]
mouse_support = true
show_title_bar = false
editor = "hx"

[gui]
font_family = "Noto Sans"
font_size = 15.5
window_width = 1280
window_height = 800
sidebar_width = 320
show_avatars = false
compact_mode = true
inline_media_max_width = 500
"#,
    )
    .unwrap();

    let home = tmp.path().to_path_buf();
    let shared = SharedSettings::resolve(
        SharedCliOverrides {
            config: Some(cfg),
            ..Default::default()
        },
        &|k| (k == "HOME").then(|| home.as_os_str().to_owned()),
    )
    .unwrap();

    // [tui] takes precedence over [app]
    assert!(shared.app.mouse_support);
    assert_eq!(shared.app.editor, vec!["hx"]);

    // [gui] resolves all fields
    assert!((shared.gui.window_width - 1280.0).abs() < f64::EPSILON);
    assert!((shared.gui.window_height - 800.0).abs() < f64::EPSILON);

    // The look is the theme's: each old key is told, and changes nothing
    assert_eq!(shared.theme, Theme::default());
    assert_eq!(shared.warnings.len(), MOVED.len() - 3);
    for (section, key, moved) in MOVED {
        let told = |w: &String| w.contains(&format!("{section}.{key}")) && w.contains(moved);
        let unset = [
            ("gui", "fonts_fallback"),
            ("tui", "show_status_bar"),
            ("app", "show_title_bar"),
        ];
        let set = !unset.contains(&(section, key));
        assert_eq!(shared.warnings.iter().any(told), set, "{key}");
    }
}

#[test]
fn the_theme_is_beside_the_config_or_where_the_command_line_says() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let resolve = |theme: Option<PathBuf>| {
        let cli = SharedCliOverrides {
            theme,
            ..Default::default()
        };
        SharedSettings::resolve(cli, &|k| {
            (k == "HOME" || k == "XDG_CONFIG_HOME").then(|| home.as_os_str().to_owned())
        })
    };
    let beside = home.join("tgrs").join(theme::FILE_NAME);
    let shared = resolve(None).unwrap();
    assert_eq!(shared.theme, Theme::default());
    assert_eq!(shared.theme_file, beside);

    std::fs::create_dir(home.join("tgrs")).unwrap();
    std::fs::write(&beside, "[chat]\navatars = false\nfoo = 1").unwrap();
    let shared = resolve(None).unwrap();
    assert!(!shared.theme.chat.avatars);
    let skipped = ["theme.toml: [chat] foo is unknown and was ignored"];
    assert_eq!(shared.warnings, skipped);

    let other = home.join("other.toml");
    let missing = resolve(Some(other.clone())).unwrap_err();
    assert!(missing.to_string().contains("other.toml"), "{missing}");
    std::fs::write(&other, "[chat]\ncompact = true").unwrap();
    let shared = resolve(Some(other.clone())).unwrap();
    assert!(shared.theme.chat.compact && shared.theme.chat.avatars);
    assert_eq!(shared.theme_file, other);
}

#[test]
fn low_memory_disables_message_db_and_auto_previews_unless_overridden() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = tmp.path().join("config.toml");
    std::fs::write(&cfg, "[app]\nlow_memory = true\n").unwrap();
    let home = tmp.path().to_path_buf();
    let shared = SharedSettings::resolve(
        SharedCliOverrides {
            config: Some(cfg.clone()),
            ..Default::default()
        },
        &|k| (k == "HOME").then(|| home.as_os_str().to_owned()),
    )
    .unwrap();
    assert!(shared.app.low_memory);
    assert!(!shared.telegram.use_message_database);
    assert!(!shared.media.auto_download_previews);
    assert!(!shared.media.autoplay);

    // Explicit opt-in overrides still win even with low_memory = true.
    std::fs::write(
        &cfg,
        "[app]\nlow_memory = true\n[telegram]\nuse_message_database = true\n[media]\nauto_download_previews = true\nautoplay = true\n",
    )
    .unwrap();
    let overridden = SharedSettings::resolve(
        SharedCliOverrides {
            config: Some(cfg),
            ..Default::default()
        },
        &|k| (k == "HOME").then(|| home.as_os_str().to_owned()),
    )
    .unwrap();
    assert!(overridden.app.low_memory);
    assert!(overridden.telegram.use_message_database);
    assert!(overridden.media.auto_download_previews);
    assert_eq!(overridden.media.autoplay, cfg!(feature = "playback"));
}

#[test]
fn unknown_config_keys_warn_and_file_config_debug_redacts_secrets() {
    let tmp = tempfile::tempdir().unwrap();
    let cfg = tmp.path().join("config.toml");
    std::fs::write(
        &cfg,
        "[app]\ntypo_key = true\n[telegram]\napi_hash = \"SECRET_HASH\"\nweird_tg = 1\n[telegram.proxy]\nserver = \"127.0.0.1\"\npassword = \"SECRET_PW\"\nsecret = \"SECRET_MT\"\nunknown_proxy = 2\n[mystery_section]\nfoo = 3\n",
    )
    .unwrap();
    let home = tmp.path().to_path_buf();
    let shared = SharedSettings::resolve(
        SharedCliOverrides {
            config: Some(cfg.clone()),
            ..Default::default()
        },
        &|k| (k == "HOME").then(|| home.as_os_str().to_owned()),
    )
    .unwrap();
    assert!(shared.warnings.iter().any(|w| w.contains("app.typo_key")));
    assert!(
        shared
            .warnings
            .iter()
            .any(|w| w.contains("telegram.weird_tg"))
    );
    assert!(
        shared
            .warnings
            .iter()
            .any(|w| w.contains("telegram.proxy.unknown_proxy"))
    );
    assert!(
        shared
            .warnings
            .iter()
            .any(|w| w.contains("[mystery_section]"))
    );

    let parsed = config::load(&cfg).unwrap().unwrap();
    let dbg = format!("{parsed:?}");
    assert!(!dbg.contains("SECRET_HASH"), "leaked api_hash: {dbg}");
    assert!(!dbg.contains("SECRET_PW"), "leaked proxy password: {dbg}");
    assert!(!dbg.contains("SECRET_MT"), "leaked proxy secret: {dbg}");
}
