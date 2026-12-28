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

#[test]
fn a_background_fills_its_space_as_asked() {
    let area = Rect::from_min_size(pos2(10.0, 0.0), vec2(100.0, 50.0));
    let whole = Rect::from_min_size(pos2(0.0, 0.0), vec2(1.0, 1.0));
    let at = |fit| placed(vec2(20.0, 20.0), area, fit);
    let middle = |size| Rect::from_center_size(area.center(), Vec2::splat(size));
    assert_eq!(at(Fit::Contain), (middle(50.0), whole));
    assert_eq!(at(Fit::Center), (middle(20.0), whole));
    assert_eq!(at(Fit::Stretch), (area, whole));
    assert_eq!(at(Fit::Cover).0, area);
    // Five beside each other, two and a half over each other
    let (rect, part) = at(Fit::Tile);
    assert_eq!((rect, part.size()), (area, vec2(5.0, 2.5)));
}
