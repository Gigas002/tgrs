use super::*;
use crate::tokens::install_for_tests;

#[test]
fn content_width_never_returns_negative() {
    install_for_tests();
    let b = Bubble {
        outgoing: false,
        bare: false,
        grouped: false,
        last_in_group: true,
        tails: false,
        max_width: 4.0,
    };
    assert!(
        b.content_width() >= 1.0,
        "content_width must not be negative: {}",
        b.content_width()
    );
}
