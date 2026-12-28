use std::{path::PathBuf, sync::Arc};

use super::*;

fn sample_params(backend: BackendKind) -> ClientParams {
    ClientParams {
        backend,
        api_id: 94575,
        api_hash: "hash".to_owned(),
        database_dir: PathBuf::from("/tmp/tgrs-client-test"),
        database_encryption_key: String::new(),
        use_file_database: false,
        use_chat_info_database: false,
        use_message_database: false,
        use_test_dc: true,
        system_language_code: "en".to_owned(),
        device_model: "test".to_owned(),
        system_version: "Linux".to_owned(),
        application_version: "0.3.0".to_owned(),
        proxy: None,
    }
}

#[test]
fn compiled_backends_match_cargo_features() {
    let backends = compiled_backends();
    #[cfg(feature = "tdlib")]
    {
        assert!(backends.contains(&BackendKind::Tdlib));
        // The backup: the default only where nothing else is built
        if !cfg!(feature = "grammers") {
            assert_eq!(default_backend(), Some(BackendKind::Tdlib));
        }
        let caps = capabilities_for(BackendKind::Tdlib).unwrap();
        assert_eq!(caps.backend, BackendKind::Tdlib);
        assert!(!caps.secret_chats);
        assert_eq!(
            caps.sponsored_messages,
            cfg!(feature = "sponsored-messages")
        );
    }
    #[cfg(feature = "grammers")]
    {
        assert!(backends.contains(&BackendKind::Grammers));
        assert_eq!(default_backend(), Some(BackendKind::Grammers));
        let caps = capabilities_for(BackendKind::Grammers).unwrap();
        assert_eq!(caps.backend, BackendKind::Grammers);
        assert!(!caps.secret_chats);
        assert_eq!(
            caps.sponsored_messages,
            cfg!(feature = "sponsored-messages")
        );
    }
    #[cfg(not(any(feature = "tdlib", feature = "grammers")))]
    {
        assert!(backends.is_empty());
        assert_eq!(default_backend(), None);
        assert!(capabilities_for(BackendKind::Tdlib).is_none());
        assert!(capabilities_for(BackendKind::Grammers).is_none());
    }
}

#[test]
fn opening_backend_matches_compiled_features() {
    #[cfg(feature = "grammers")]
    {
        let store = Arc::new(Store::default());
        let client = Client::open(store, sample_params(BackendKind::Grammers))
            .expect("grammers backend is compiled in");
        assert_eq!(client.capabilities().backend, BackendKind::Grammers);
        assert!(!client.capabilities().secret_chats);
    }
    #[cfg(not(feature = "grammers"))]
    {
        let store = Arc::new(Store::default());
        let err = Client::open(store, sample_params(BackendKind::Grammers))
            .err()
            .expect("grammers backend is not compiled");
        assert!(err.message.contains("grammers"), "{err}");
    }

    #[cfg(not(feature = "tdlib"))]
    {
        let store = Arc::new(Store::default());
        let err = Client::open(store, sample_params(BackendKind::Tdlib))
            .err()
            .expect("tdlib backend disabled");
        assert!(
            err.message.contains("tdlib") || err.message.contains("no Telegram backend"),
            "{err}"
        );
    }
}
