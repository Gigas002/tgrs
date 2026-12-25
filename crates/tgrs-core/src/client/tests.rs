use std::path::PathBuf;

use super::{BackendKind, ClientParams, Proxy, ProxyKind};

#[test]
fn client_params_debug_hides_secrets() {
    let params = ClientParams {
        backend: BackendKind::Tdlib,
        api_id: 12345,
        api_hash: "super-secret-api-hash".to_owned(),
        database_dir: PathBuf::from("/tmp/db"),
        database_encryption_key: "secret-db-key".to_owned(),
        use_file_database: true,
        use_chat_info_database: true,
        use_message_database: true,
        use_test_dc: false,
        system_language_code: "en".to_owned(),
        device_model: "tgrs".to_owned(),
        system_version: "Linux".to_owned(),
        application_version: "0.3.0".to_owned(),
        proxy: Some(Proxy {
            server: "127.0.0.1".to_owned(),
            port: 1080,
            kind: ProxyKind::Socks5 {
                username: "alice".to_owned(),
                password: "secret-proxy-password".to_owned(),
            },
        }),
    };
    let rendered = format!("{params:?}");
    assert!(!rendered.contains("super-secret-api-hash"), "{rendered}");
    assert!(!rendered.contains("secret-db-key"), "{rendered}");
    assert!(!rendered.contains("secret-proxy-password"), "{rendered}");
    assert!(rendered.contains("<redacted>"), "{rendered}");
}
