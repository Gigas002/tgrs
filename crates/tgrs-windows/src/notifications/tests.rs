use notify_rust::CloseReason;

use super::*;

#[test]
fn only_so_many_wait_for_a_click() {
    let taken = AtomicUsize::new(0);
    let mut slots: Vec<_> = (0..MAX_CLICKABLE).map(|_| Slot::take(&taken)).collect();
    assert!(slots.iter().all(Option::is_some));
    assert!(Slot::take(&taken).is_none());
    // One that is gone makes room for another
    slots.pop();
    assert!(Slot::take(&taken).is_some());
}

#[test]
fn only_activation_responses_trigger_click() {
    assert!(is_click(&NotificationResponse::Default));
    assert!(is_click(&NotificationResponse::Action(
        "default".to_owned()
    )));
    assert!(!is_click(&NotificationResponse::Closed(
        CloseReason::Dismissed
    )));
    assert!(!is_click(&NotificationResponse::Closed(
        CloseReason::Expired
    )));
    assert!(!is_click(&NotificationResponse::Closed(
        CloseReason::CloseAction
    )));
}
