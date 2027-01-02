use super::*;

#[test]
fn a_ring_stays_in_its_square() {
    // A line of 3 around a circle of 25, of which 0.3 of 157.08 are there
    let ring = ring(53.0, 3.0, LENGTH);
    assert!(ring.contains("viewBox='0 0 53 53'"), "{ring}");
    assert!(ring.contains("r='25'"), "{ring}");
    assert!(ring.contains("stroke-dasharray='47.124 109.956'"), "{ring}");
}

#[test]
fn a_ring_is_as_long_as_there_is_something_of_what_it_shows() {
    assert_eq!(length(0.5), 181.0 / 360.0);
    assert_eq!((length(1.0), length(7.0)), (1.0, 1.0));
    assert!(length(0.0) > 0.0);
    assert_eq!(length(0.5), length(0.501));
}
