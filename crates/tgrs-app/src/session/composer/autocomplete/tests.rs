use tgrs_core::model::{MessageEntry, TdMessageSender, UserRecord};

use super::*;

#[test]
fn detects_mentions_hashtags_commands_and_emoji_shortcodes() {
    let alice = UserRecord {
        id: 2,
        first_name: "Alice".into(),
        last_name: "Liddell".into(),
        active_usernames: vec!["alice".into()],
        ..UserRecord::default()
    };
    let bob = UserRecord {
        id: 3,
        first_name: "Bob".into(),
        active_usernames: vec!["bob".into()],
        ..UserRecord::default()
    };
    let msgs = vec![
        MessageEntry::plain(1, TdMessageSender::User(2), "working on #rustlang", 100),
        MessageEntry::plain(2, TdMessageSender::User(2), "try /status now", 101),
    ];

    let (tr, items) = suggestions("hey @al", &[&alice, &bob], &msgs).unwrap();
    assert_eq!(tr.kind, TriggerKind::Mention);
    assert_eq!(items[0].insert, "@alice");
    assert_eq!(apply_suggestion("hey @al", &tr, &items[0]), "hey @alice ");

    let (tr, items) = suggestions("love #ru", &[&alice], &msgs).unwrap();
    assert_eq!(tr.kind, TriggerKind::Hashtag);
    assert_eq!(items[0].insert, "#rustlang");

    let (tr, items) = suggestions("/st", &[&alice], &msgs).unwrap();
    assert_eq!(tr.kind, TriggerKind::Command);
    assert!(items.iter().any(|s| s.insert == "/start"));
    assert!(items.iter().any(|s| s.insert == "/status"));

    let (tr, items) = suggestions("so cool :roc", &[], &[]).unwrap();
    assert_eq!(tr.kind, TriggerKind::Emoji);
    assert_eq!(items[0].insert, "🚀");
    assert_eq!(
        apply_suggestion("so cool :roc", &tr, &items[0]),
        "so cool 🚀 "
    );
}

#[test]
fn detects_first_http_or_https_url() {
    assert_eq!(
        detect_url("check https://example.org/docs out"),
        Some("https://example.org/docs".into())
    );
    assert_eq!(detect_url("no link here"), None);
}

#[test]
fn apply_suggestion_handles_mid_utf8_trigger_start_without_panicking() {
    let trigger = ActiveTrigger {
        kind: TriggerKind::Emoji,
        start: 2, // inside 4-byte emoji "😀"
        query: "roc".into(),
    };
    let suggestion = Suggestion {
        label: "🚀".into(),
        detail: ":rocket:".into(),
        insert: "🚀".into(),
    };
    assert_eq!(apply_suggestion("😀:roc", &trigger, &suggestion), "🚀 ");
}
