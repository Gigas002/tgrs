use super::*;

#[test]
fn a_ring_stays_in_its_square() {
    // A line of 3 around a circle of 25, of which 0.3 of 157.08 are there
    let ring = ring(53.0, 3.0);
    assert!(ring.contains("viewBox='0 0 53 53'"), "{ring}");
    assert!(ring.contains("r='25'"), "{ring}");
    assert!(ring.contains("stroke-dasharray='47.124 109.956'"), "{ring}");
}
