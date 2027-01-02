use super::*;

#[test]
fn only_the_corners_of_all_buttons_are_round() {
    let all = [1.0, 2.0, 3.0, 4.0];
    let of = |at, in_row| corners(all, 6.0, at, 2, in_row);
    assert_eq!(of([0, 0], 2), [1.0, 6.0, 6.0, 6.0]);
    assert_eq!(of([0, 1], 2), [6.0, 2.0, 6.0, 6.0]);
    assert_eq!(of([1, 0], 1), [6.0, 6.0, 3.0, 4.0]);
    assert_eq!(corners(all, 6.0, [0, 0], 1, 1), all);
    assert_eq!(of([1, 1], 3), [6.0; 4]);
}
