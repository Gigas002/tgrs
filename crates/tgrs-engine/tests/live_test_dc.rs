//! Live Telegram Test-DC end-to-end compliance harness (`#29`, `docs/COMPLIANCE.md` §3.4).
//!
//! Every test in this file is `#[ignore]` so normal `cargo test` runs stay 100% offline,
//! isolated, and deterministic. To execute manually against Telegram's official Test DC 2
//! using a synthetic test phone number (`+999662XXXX`, fixed login code `22222` — never a
//! real phone number or production account):
//!
//! ```sh
//! TGRS_TEST_DC_API_ID=<your-api-id> \
//! TGRS_TEST_DC_API_HASH=<your-api-hash> \
//! TGRS_TEST_DC_PHONE=+9996624242 \
//! cargo test -p tgrs-engine --test live_test_dc -- --ignored --nocapture
//! ```
//!
//! Optional environment variables:
//! - `TGRS_TEST_DC_CODE` (default `"22222"` for Test DC 2 `+999662XXXX` numbers)
//! - `TGRS_TEST_DC_PASSWORD` (2FA cloud password, if configured on the synthetic test account)
//! - `TGRS_TEST_DC_EMAIL` / `TGRS_TEST_DC_EMAIL_CODE` (if Test DC requests email verification)

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tgrs_core::client::{Authenticator, BackendKind, ClientParams, Login, Unattended};
use tgrs_core::model::{Audience, Destination, PrivacyRules, PrivacySetting, TdChatList};
use tgrs_core::store::Store;
use tgrs_engine::client::Client;
use tgrs_engine::db::ENGINE_DB_FILENAME;

struct TestDcEnv {
    api_id: i32,
    api_hash: String,
    phone: String,
    code: String,
    password: String,
    email: String,
    email_code: String,
}

impl TestDcEnv {
    fn from_env() -> Self {
        let api_id: i32 = std::env::var("TGRS_TEST_DC_API_ID")
            .expect(
                "set TGRS_TEST_DC_API_ID (from https://my.telegram.org) to run live Test-DC tests",
            )
            .parse()
            .expect("TGRS_TEST_DC_API_ID must be a valid i32");
        let api_hash = std::env::var("TGRS_TEST_DC_API_HASH").expect(
            "set TGRS_TEST_DC_API_HASH (from https://my.telegram.org) to run live Test-DC tests",
        );
        assert!(
            !api_hash.trim().is_empty(),
            "TGRS_TEST_DC_API_HASH must not be empty"
        );

        let phone =
            std::env::var("TGRS_TEST_DC_PHONE").unwrap_or_else(|_| "+9996624242".to_owned());
        assert!(
            phone.starts_with("+99966"),
            "refusing to run live Test-DC harness against non-synthetic phone `{phone}`; \
             use Telegram's synthetic +999662XXXX test number format"
        );

        let code = std::env::var("TGRS_TEST_DC_CODE").unwrap_or_else(|_| "22222".to_owned());
        let password = std::env::var("TGRS_TEST_DC_PASSWORD").unwrap_or_default();
        let email = std::env::var("TGRS_TEST_DC_EMAIL").unwrap_or_default();
        let email_code = std::env::var("TGRS_TEST_DC_EMAIL_CODE").unwrap_or_default();

        Self {
            api_id,
            api_hash,
            phone,
            code,
            password,
            email,
            email_code,
        }
    }
}

struct TestDcAuthenticator {
    phone: String,
    code: String,
    password: String,
    email: String,
    email_code: String,
    errors: Vec<String>,
}

impl Authenticator for TestDcAuthenticator {
    fn login(&mut self) -> Login {
        Login::PhoneNumber(self.phone.clone())
    }

    fn code(&mut self) -> String {
        self.code.clone()
    }

    fn email_address(&mut self) -> String {
        self.email.clone()
    }

    fn email_code(&mut self) -> String {
        self.email_code.clone()
    }

    fn password(&mut self) -> String {
        self.password.clone()
    }

    fn registration(&mut self) -> (String, String) {
        ("Tgrs".to_owned(), "TestDc".to_owned())
    }

    fn confirm_link(&mut self, _link: &str) {}

    fn report_error(&mut self, message: &str) {
        self.errors.push(message.to_owned());
    }
}

fn test_dc_params(env: &TestDcEnv, dir: &Path, encryption_key: &str) -> ClientParams {
    ClientParams {
        backend: BackendKind::Grammers,
        api_id: env.api_id,
        api_hash: env.api_hash.clone(),
        database_dir: dir.to_path_buf(),
        database_encryption_key: encryption_key.to_owned(),
        use_file_database: true,
        use_chat_info_database: true,
        use_message_database: true,
        use_test_dc: true,
        system_language_code: "en".to_owned(),
        device_model: "tgrs-live-test-dc".to_owned(),
        system_version: std::env::consts::OS.to_owned(),
        application_version: env!("CARGO_PKG_VERSION").to_owned(),
        proxy: None,
    }
}

fn assert_db_files_contain_no_plaintext(db_path: &Path, needles: &[&str]) {
    if !cfg!(any(feature = "sqlite", feature = "turso")) {
        return;
    }
    let mut found_any_file = false;
    for suffix in ["", "-wal", "-shm"] {
        let candidate = PathBuf::from(format!("{}{suffix}", db_path.display()));
        if let Ok(bytes) = std::fs::read(&candidate) {
            found_any_file = true;
            for needle in needles {
                assert!(
                    !bytes.windows(needle.len()).any(|w| w == needle.as_bytes()),
                    "plaintext `{needle}` leaked in {}",
                    candidate.display()
                );
            }
        }
    }
    assert!(
        found_any_file,
        "expected persisted engine database at {}",
        db_path.display()
    );
}

#[tokio::test]
#[ignore = "requires live Telegram Test-DC network access and TGRS_TEST_DC_API_ID / TGRS_TEST_DC_API_HASH"]
async fn live_test_dc_auth_resume_encryption_messaging_and_privacy() {
    let env = TestDcEnv::from_env();
    let dir = tempfile::tempdir().expect("create isolated temp dir");
    let db_path = dir.path().join(ENGINE_DB_FILENAME);
    let initial_key = "live-test-dc-encryption-key-v1";
    let rotated_key = "live-test-dc-encryption-key-v2";

    // 1. Fresh sign-in on Telegram Test DC with encrypted engine.db.
    let store = Arc::new(Store::default());
    let mut client = Client::open(store.clone(), test_dc_params(&env, dir.path(), initial_key))
        .expect("open tgrs-engine client");
    let mut auth = TestDcAuthenticator {
        phone: env.phone.clone(),
        code: env.code.clone(),
        password: env.password.clone(),
        email: env.email.clone(),
        email_code: env.email_code.clone(),
        errors: Vec::new(),
    };
    client.authorize(&mut auth).await;
    assert!(
        client.is_authorized(),
        "Test-DC authorization failed; errors: {:?}",
        auth.errors
    );
    assert!(client.is_database_encrypted());
    let me = store.me();
    assert_ne!(me, 0, "expected authenticated Test-DC user id");
    assert!(
        client
            .db()
            .has_encrypted_auth_keys()
            .await
            .expect("query encrypted auth keys"),
        "expected encrypted auth keys in engine.db"
    );
    client.close().await;

    // 2. Cold reopen and unattended encrypted session resume.
    let store2 = Arc::new(Store::default());
    let mut resumed = Client::open(
        store2.clone(),
        test_dc_params(&env, dir.path(), initial_key),
    )
    .expect("reopen tgrs-engine client");
    let mut unattended = Unattended;
    resumed.authorize(&mut unattended).await;
    assert!(
        resumed.is_authorized(),
        "expected unattended session resume from encrypted engine.db"
    );
    assert_eq!(store2.me(), me);

    // 3. Messaging round-trip in Saved Messages (send -> edit -> verify encrypted at rest -> delete).
    let req = resumed.requests();
    let _ = req.load_chats(TdChatList::Main, 20).await;
    store2.open_chat(me);

    let sent_marker = "TGRS_LIVE_TEST_DC_ORIGINAL_9014";
    let edited_marker = "TGRS_LIVE_TEST_DC_EDITED_9014";

    let sent = req
        .send_message(
            Destination {
                chat_id: me,
                topic: None,
                reply_to: None,
                reply_quote: None,
                silent: false,
            },
            sent_marker.to_owned(),
        )
        .await
        .expect("send message to Saved Messages on Test DC");
    assert_ne!(sent.id(), 0);

    req.edit_message(sent.id(), edited_marker.to_owned())
        .await
        .expect("edit message in Saved Messages on Test DC");

    assert_db_files_contain_no_plaintext(&db_path, &[sent_marker, edited_marker]);

    req.delete_messages(me, vec![sent.id()], true).await;
    let remaining = resumed
        .db()
        .load_messages(me, None, 0, 50)
        .await
        .expect("load cached Saved Messages after delete");
    assert!(
        remaining.iter().all(|m| m.id() != sent.id()),
        "deleted message {} must be removed from local engine.db",
        sent.id()
    );

    // 4. Privacy settings real RPC round-trip (#26).
    let privacy = req
        .privacy_settings()
        .await
        .expect("fetch server privacy settings on Test DC");
    let target_rules = PrivacyRules {
        audience: Audience::Nobody,
        ..PrivacyRules::default()
    };
    req.set_privacy_rules(PrivacySetting::PhoneNumber, &target_rules)
        .await
        .expect("update PhoneNumber privacy rule on Test DC");
    let updated_privacy = req
        .privacy_settings()
        .await
        .expect("re-fetch privacy settings after update");
    assert_eq!(
        updated_privacy
            .rules(PrivacySetting::PhoneNumber)
            .expect("PhoneNumber privacy rule present")
            .audience,
        Audience::Nobody
    );
    // Restore original PhoneNumber rule.
    if let Some(original) = privacy.rules(PrivacySetting::PhoneNumber) {
        let _ = req
            .set_privacy_rules(PrivacySetting::PhoneNumber, original)
            .await;
    }

    // 5. Active sessions & unread mentions smoke checks (#28, COMPLIANCE §5.1).
    let sessions = req
        .active_sessions()
        .await
        .expect("fetch active sessions on Test DC");
    assert!(!sessions.is_empty(), "expected at least one active session");
    let _ = req
        .next_unread_mention(me, None)
        .await
        .expect("query unread mentions on Test DC");

    // 6. Key rotation on live persisted DB and clean logout.
    resumed
        .set_database_encryption_key(rotated_key.to_owned())
        .await
        .expect("rotate engine.db encryption key");
    assert_db_files_contain_no_plaintext(&db_path, &[sent_marker, edited_marker]);

    resumed.log_out().await;
    assert!(!resumed.is_authorized());
}
