use super::*;

fn area() -> Bounds<Pixels> {
    Bounds::new(point(px(10.0), px(0.0)), size(px(100.0), px(50.0)))
}

#[test]
fn a_background_fills_its_space_as_asked() {
    let at = |fit| placed(size(px(20.0), px(20.0)), area(), fit);
    let middle = |side| {
        vec![Bounds::centered_at(
            area().center(),
            size(px(side), px(side)),
        )]
    };
    assert_eq!(at(Fit::Contain), middle(50.0));
    assert_eq!(at(Fit::Center), middle(20.0));
    assert_eq!(at(Fit::Cover), middle(100.0));
    assert_eq!(at(Fit::Stretch), vec![area()]);
    // Five beside each other, two and a half over each other
    let tiles = at(Fit::Tile);
    assert_eq!(tiles.len(), 15);
    assert_eq!(tiles[14].origin, point(px(90.0), px(40.0)));
}

#[test]
fn a_tiny_picture_is_not_drawn_millions_of_times() {
    let space = Bounds::new(point(px(0.0), px(0.0)), size(px(4000.0), px(2000.0)));
    let tiles = placed(size(px(1.0), px(1.0)), space, Fit::Tile);
    assert!(tiles.len() as f32 <= MAX_TILES, "{}", tiles.len());
}

#[test]
fn an_empty_picture_or_space_draws_nothing() {
    let nothing = size(px(0.0), px(0.0));
    assert!(placed(nothing, area(), Fit::Cover).is_empty());
    let space = Bounds::new(point(px(0.0), px(0.0)), nothing);
    assert!(placed(size(px(1.0), px(1.0)), space, Fit::Tile).is_empty());
}

#[test]
fn a_picture_is_as_large_as_its_box_whatever_its_shape() {
    let mut picture = over(gpui::img("tall.png"));
    let style = picture.style();
    assert_eq!(style.position, Some(gpui::Position::Absolute));
    let whole = Some(gpui::relative(1.0).into());
    assert_eq!((style.size.width, style.size.height), (whole, whole));
}

#[test]
fn pixels_keep_their_colors() {
    let picture = of_pixels(2, 1, vec![1, 2, 3, 255, 4, 5, 6, 128]).unwrap();
    // GPUI's order: blue, green, red
    let bytes: &[u8] = &[3, 2, 1, 255, 6, 5, 4, 128];
    assert_eq!(picture.as_bytes(0), Some(bytes));
    assert!(of_pixels(2, 2, vec![0; 8]).is_none(), "too few");
}

#[test]
fn decorations_anchor_and_offset_inside_their_pane() {
    let pic = size(px(20.0), px(20.0));
    let (_, boxes) = placed_in(
        pic,
        area(),
        Anchor::BottomRight,
        Fit::Contain,
        Some([30.0, 20.0]),
        [-4.0, -6.0],
    );
    assert_eq!(boxes.len(), 1);
    assert_eq!(boxes[0].origin, point(px(81.0), px(24.0)));
    assert_eq!(boxes[0].size, size(px(20.0), px(20.0)));
}
