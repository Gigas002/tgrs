use super::*;

const TAKES: [f64; 2] = [0.2, 1.0];

#[test]
fn it_comes_and_goes_by_and_by() {
    let mut coming = Coming::default();
    assert!(!coming.is_seen());
    assert!(coming.turn(true, false));
    assert!(coming.is_seen());
    assert!(coming.advance(0.1, TAKES));
    assert_eq!(coming.part(), 0.5);
    assert!(!coming.advance(0.2, TAKES));
    assert_eq!(coming.part(), 1.0);

    assert!(coming.turn(false, false));
    assert!(coming.advance(0.5, TAKES));
    assert_eq!(coming.part(), 0.5);
    // It turns where it is
    assert!(coming.turn(true, false));
    assert!(!coming.advance(0.1, TAKES));
    assert!(coming.turn(false, false));
    assert!(!coming.advance(1.5, TAKES));
    assert!(!coming.is_seen());
}

#[test]
fn at_once_nothing_moves() {
    let mut coming = Coming::default();
    assert!(!coming.turn(true, true));
    assert_eq!(coming.part(), 1.0);
    assert!(!coming.turn(false, true));
    assert!(!coming.is_seen());
}
