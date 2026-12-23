use super::*;

#[test]
fn typing_is_told_every_few_seconds_per_chat() {
    let mut notice = TypingNotice::default();
    let start = Instant::now();
    let after = |secs| start + Duration::from_secs(secs);
    assert!(notice.due(1, None, start));
    assert!(!notice.due(1, None, after(3)));
    assert!(notice.due(1, None, after(4)));
    assert!(notice.due(2, None, after(5)));
    assert!(notice.due(2, Some(7), after(5)));
    notice.reset();
    assert!(notice.due(2, Some(7), after(5)));
}

#[test]
fn forwarding_tells_where_and_how_many() {
    let told = |count, result| forward_status("Ferris", count, result);
    assert_eq!(told(1, Ok(0)), ("Forwarded to Ferris".into(), false));
    assert_eq!(
        told(3, Ok(0)),
        ("Forwarded 3 messages to Ferris".into(), false)
    );
    assert_eq!(
        told(3, Ok(1)),
        ("Forwarded 2 of 3 messages to Ferris".into(), true)
    );
    assert_eq!(told(2, Ok(2)), ("Can't forward to Ferris".into(), true));
    assert_eq!(
        told(1, Err("CHAT_WRITE_FORBIDDEN".into())),
        ("Can't forward to Ferris: CHAT_WRITE_FORBIDDEN".into(), true)
    );
}
