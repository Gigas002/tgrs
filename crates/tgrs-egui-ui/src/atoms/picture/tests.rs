use super::*;

#[test]
fn a_wide_picture_loses_its_sides_in_a_square() {
    let part = cover_part(vec2(200.0, 100.0), vec2(50.0, 50.0));
    assert_eq!(part.min, pos2(0.25, 0.0));
    assert_eq!(part.max, pos2(0.75, 1.0));
}

#[test]
fn a_picture_not_loaded_yet_is_whole() {
    let part = cover_part(Vec2::ZERO, vec2(50.0, 50.0));
    assert_eq!(part.size(), vec2(1.0, 1.0));
}
