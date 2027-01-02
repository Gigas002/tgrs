use super::*;
use crate::tokens::install_for_tests;

/// The only message of a person.
const ALONE: Bubble = Bubble {
    outgoing: false,
    bare: false,
    covered: false,
    grouped: false,
    last_in_group: true,
    over_buttons: false,
    tail: None,
    max_width: 400.0,
};

#[test]
fn over_buttons_a_bubble_has_neither_a_tail_nor_round_corners() {
    install_for_tests();
    let [radius, small] = ALONE.radii();
    let curved = Bubble {
        tail: Some(Tail::Curve),
        ..ALONE
    };
    assert_eq!(curved.corners(), [radius, radius, radius, 0.0]);
    let over = Bubble {
        over_buttons: true,
        ..curved
    };
    assert_eq!(over.corners(), [radius, radius, small, small]);
    assert_eq!(over.shown_tail(), None);
    assert_eq!(over.corners_of_buttons(), [radius; 2]);
    let followed = Bubble {
        last_in_group: false,
        ..over
    };
    assert_eq!(followed.corners_of_buttons(), [small, radius]);
}

#[test]
fn content_width_never_returns_negative() {
    install_for_tests();
    let b = Bubble {
        max_width: 4.0,
        ..ALONE
    };
    assert!(
        b.content_width() >= 1.0,
        "content_width must not be negative: {}",
        b.content_width()
    );
}
