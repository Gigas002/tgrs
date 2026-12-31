use super::*;
use crate::tokens::install_for_tests;

#[test]
fn only_the_corners_of_all_buttons_are_round() {
    install_for_tests();
    let small = small_corner();
    let all = [1.0, 2.0, 3.0, 4.0];
    let of = |at, in_row| corners(all, at, 2, in_row);
    assert_eq!(of([0, 0], 2), [1.0, small, small, small]);
    assert_eq!(of([0, 1], 2), [small, 2.0, small, small]);
    assert_eq!(of([1, 0], 1), [small, small, 3.0, 4.0]);
    assert_eq!(corners(all, [0, 0], 1, 1), all);
    assert_eq!(of([1, 1], 3), [small; 4]);
}
