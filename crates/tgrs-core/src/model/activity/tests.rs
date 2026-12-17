use super::*;

#[test]
fn activity_text_formats_private_and_group_actions() {
    assert_eq!(activity_text(&[], true), None);
    assert_eq!(
        activity_text(&[("Alice".to_owned(), ActivityKind::Typing)], false),
        Some("typing…".to_owned())
    );
    assert_eq!(
        activity_text(&[("Alice".to_owned(), ActivityKind::Typing)], true),
        Some("Alice is typing…".to_owned())
    );
    assert_eq!(
        activity_text(
            &[
                ("Alice".to_owned(), ActivityKind::Typing),
                ("Bob".to_owned(), ActivityKind::Typing),
            ],
            true
        ),
        Some("Alice and Bob are typing…".to_owned())
    );
    assert_eq!(
        activity_text(
            &[
                ("Alice".to_owned(), ActivityKind::Typing),
                ("Bob".to_owned(), ActivityKind::SendingFile),
            ],
            true
        ),
        Some("Alice and Bob are busy…".to_owned())
    );
}
