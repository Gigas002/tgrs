use super::*;

#[test]
fn nothing_is_printed_over_the_tui() {
    assert!(!logs_to_terminal(&Command::Tui));
    assert!(!logs_to_terminal(&Command::Demo));
    assert!(logs_to_terminal(&Command::Logout));
}
