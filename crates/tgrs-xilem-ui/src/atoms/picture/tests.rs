use super::*;

#[test]
fn a_background_fills_its_space_as_asked() {
    let area = Size::new(100.0, 50.0);
    let at = |fit| placed(Size::new(20.0, 20.0), area, fit).unwrap();
    let all = area.to_rect();
    let moved = |scale, x, y| Affine::scale(scale).then_translate(Vec2::new(x, y));
    assert_eq!(at(Fit::Cover), (all, moved(5.0, 0.0, -25.0)));
    let middle = Rect::new(25.0, 0.0, 75.0, 50.0);
    assert_eq!(at(Fit::Contain), (middle, moved(2.5, 25.0, 0.0)));
    let middle = Rect::new(40.0, 15.0, 60.0, 35.0);
    assert_eq!(at(Fit::Center), (middle, moved(1.0, 40.0, 15.0)));
    assert_eq!(at(Fit::Stretch), (all, Affine::scale_non_uniform(5.0, 2.5)));
    assert_eq!(at(Fit::Tile), (all, Affine::IDENTITY));
}

#[test]
fn an_empty_picture_or_space_draws_nothing() {
    let some = Size::new(1.0, 1.0);
    assert_eq!(placed(Size::ZERO, some, Fit::Cover), None);
    assert_eq!(placed(some, Size::ZERO, Fit::Tile), None);
}

#[test]
fn decorations_anchor_and_offset_inside_their_pane() {
    let area = Size::new(100.0, 50.0);
    let (seen, _) = placed_in(
        Size::new(20.0, 20.0),
        area,
        Anchor::BottomRight,
        Fit::Contain,
        Some([30.0, 20.0]),
        [-4.0, -6.0],
    )
    .unwrap();
    assert_eq!(seen, Rect::new(71.0, 24.0, 91.0, 44.0));
}
