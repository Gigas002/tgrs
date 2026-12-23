use super::*;

#[test]
fn a_failed_lookup_says_why() {
    assert_eq!(
        find_failure("ferris", "USERNAME_NOT_OCCUPIED"),
        "No one is @ferris"
    );
    assert_eq!(
        find_failure("a", "USERNAME_INVALID"),
        "@a isn't a valid username"
    );
    assert_eq!(
        find_failure("ferris", "Timeout"),
        "Can't find @ferris: Timeout"
    );
}

#[test]
fn a_pinned_chat_at_the_edge_says_which() {
    assert_eq!(
        pin_move_failure(PinMoveError::AtEdge, true),
        "It's already the first pinned chat."
    );
    assert_eq!(
        pin_move_failure(PinMoveError::AtEdge, false),
        "It's already the last pinned chat."
    );
}
