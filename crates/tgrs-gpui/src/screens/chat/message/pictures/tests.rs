use super::*;

#[test]
fn only_the_outer_corners_of_an_album_are_round() {
    let corners = [1.0, 2.0, 3.0, 4.0].map(px);
    let of = |row, at| tile_corners(corners, row, at).map(f32::from);
    // One over two
    assert_eq!(of((0, 2), (0, 1)), [1.0, 2.0, 0.0, 0.0]);
    assert_eq!(of((1, 2), (0, 2)), [0.0, 0.0, 0.0, 4.0]);
    assert_eq!(of((1, 2), (1, 2)), [0.0, 0.0, 3.0, 0.0]);
    assert_eq!(of((0, 1), (0, 1)), [1.0, 2.0, 3.0, 4.0]);
}
