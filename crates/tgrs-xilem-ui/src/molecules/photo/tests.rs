use super::*;

#[test]
fn a_picture_near_the_corners_of_its_place_is_as_round() {
    // 10 over and under it, and nothing beside it
    let wide = Size::new(400.0, 180.0);
    assert_eq!(inset(Size::new(200.0, 110.0), wide), 10.0);
    // Beside a high one
    assert_eq!(inset(Size::new(200.0, 100.0), Size::new(50.0, 100.0)), 75.0);
}
