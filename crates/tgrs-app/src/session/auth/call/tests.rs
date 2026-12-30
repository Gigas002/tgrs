use super::*;

const SECOND: Duration = Duration::from_secs(1);

#[test]
fn it_counts_down_second_by_second() {
    let now = Instant::now();
    let mut call = Call::after(61, now);
    assert_eq!(call.says(), "Telegram will call you in 1:01");
    assert_eq!(call.next_change(now), Some(SECOND));
    // Somebody looks in the middle of a second
    let later = now + SECOND * 3 / 2;
    assert_eq!(call.next_change(later), Some(Duration::ZERO));
    assert!(!call.pass(later));
    assert_eq!(call.says(), "Telegram will call you in 1:00");
    assert_eq!(call.next_change(later), Some(SECOND / 2));
    assert!(!call.pass(now + SECOND * 60));
    assert_eq!(call.says(), "Telegram will call you in 0:01");
}

#[test]
fn telegram_is_asked_once() {
    let now = Instant::now();
    let mut call = Call::after(2, now);
    assert!(call.pass(now + SECOND * 5));
    assert_eq!(call, Call::Asked);
    assert!(!call.pass(now + SECOND * 6));
    assert_eq!(call.next_change(now + SECOND * 6), None);
}
