use super::*;

#[test]
fn td_params_debug_hides_secrets() {
    let params = TdParams {
        backend: tgrs_core::client::BackendKind::Tdlib,
        api_id: 42,
        api_hash: "api-hash-secret".into(),
        database_dir: "/data/tg".into(),
        database_encryption_key: "database-key-secret".into(),
        use_file_database: true,
        use_chat_info_database: true,
        use_message_database: true,
        use_test_dc: false,
        system_language_code: "en".into(),
        device_model: "Desktop".into(),
        system_version: "Linux".into(),
        application_version: "1.0.0".into(),
        proxy: Some(Proxy {
            server: "proxy.example".into(),
            port: 1080,
            kind: ProxyKind::Socks5 {
                username: "user".into(),
                password: "proxy-password-secret".into(),
            },
        }),
    };

    let debug = format!("{params:?}");
    assert!(!debug.contains("secret"), "{debug}");
    assert!(debug.contains("database_encrypted: true"), "{debug}");
    assert!(debug.contains("proxy.example:1080"), "{debug}");
}

#[test]
fn logging_is_configured_without_a_client() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tdlib.log");
    let logging = TdLogging {
        verbosity_level: 1,
        path: path.clone(),
        redirect_stderr: false,
    };
    configure_logging(&logging).unwrap();

    let level = tdlib_rs::execute(serde_json::json!({"@type": "getLogVerbosityLevel"})).unwrap();
    assert_eq!(level["verbosity_level"], 1);
    let stream = tdlib_rs::execute(serde_json::json!({"@type": "getLogStream"})).unwrap();
    assert_eq!(stream["path"], path.to_string_lossy().as_ref());

    // Back to TDLib's defaults for other tests
    tdlib_rs::execute(serde_json::json!({
        "@type": "setLogStream",
        "log_stream": {"@type": "logStreamDefault"},
    }))
    .unwrap();
}

#[test]
fn albums_hold_ten_files_split_evenly() {
    let paths = |n: usize| (0..n).map(|i| i.to_string()).collect::<Vec<_>>();
    let sizes = |n| {
        album_groups(&paths(n))
            .iter()
            .map(|g| g.len())
            .collect::<Vec<_>>()
    };
    assert!(sizes(0).is_empty());
    assert_eq!(sizes(1), [1]);
    assert_eq!(sizes(2), [2]);
    assert_eq!(sizes(10), [10]);
    // No album is left with a single file
    assert_eq!(sizes(11), [6, 5]);
    assert_eq!(sizes(21), [7, 7, 7]);
    // The order is kept
    let all = paths(12);
    let groups = album_groups(&all);
    assert_eq!(groups.concat(), all);
}

#[test]
fn photos_are_told_by_their_extension() {
    assert!(is_photo("/tmp/a.jpg"));
    assert!(is_photo("/tmp/a.JPEG"));
    assert!(is_photo("/tmp/a b.png"));
    assert!(is_photo("/tmp/a.webp"));
    // GIFs are animations, other files documents
    assert!(!is_photo("/tmp/a.gif"));
    assert!(!is_photo("/tmp/a.pdf"));
    assert!(!is_photo("/tmp/jpg"));
}

#[test]
fn files_are_sent_in_their_order() {
    let paths = ["a.jpg", "b.pdf", "c.png"].map(String::from).to_vec();
    assert_eq!(send_groups(&paths, SendAs::Files), [paths]);
}

#[test]
fn photos_go_in_albums_apart_from_files() {
    let paths = ["a.jpg", "b.pdf", "c.png", "d.txt"]
        .map(String::from)
        .to_vec();
    assert_eq!(
        send_groups(&paths, SendAs::Photos),
        [vec!["a.jpg", "c.png"], vec!["b.pdf", "d.txt"]]
    );
    // Only photos: no empty album of files
    let photos = ["a.jpg", "c.png"].map(String::from).to_vec();
    assert_eq!(send_groups(&photos, SendAs::Photos), [photos]);
    // Eleven photos are split evenly too
    let many: Vec<String> = (0..11).map(|i| format!("{i}.png")).collect();
    let sizes: Vec<usize> = send_groups(&many, SendAs::Photos)
        .iter()
        .map(Vec::len)
        .collect();
    assert_eq!(sizes, [6, 5]);
}

#[test]
fn tdlib_capabilities_do_not_advertise_secret_chats() {
    let caps = tdlib_capabilities();
    assert_eq!(caps.backend, tgrs_core::client::BackendKind::Tdlib);
    assert!(!caps.secret_chats);
    assert!(caps.tdlib_logging);
}

#[test]
fn custom_emoji_reaction_uses_core_placeholder_constant() {
    let emoji = crate::convert::reaction_emoji(&tdlib_rs::enums::ReactionType::CustomEmoji(
        tdlib_rs::types::ReactionTypeCustomEmoji {
            custom_emoji_id: 42,
        },
    ));
    assert_eq!(emoji, tgrs_core::model::Reaction::CUSTOM);
}
