use xilem::masonry::{
    kurbo::{Rect, Size},
    layout::UnitPoint,
};

use super::{Corner, GAP, MARGIN};

const WINDOW: Size = Size::new(1000.0, 800.0);

fn at(x: f64, y: f64) -> Rect {
    Rect::from_origin_size((x, y), (40.0, 30.0))
}

#[test]
fn a_popup_opens_into_the_window() {
    let corner = Corner::of(at(900.0, 760.0), WINDOW);
    assert_eq!(corner.point(), UnitPoint::BOTTOM_RIGHT);
    // The right of it is that of its button, and it is over that
    assert_eq!(corner.moved(300.0, WINDOW), (-60.0, -(40.0 + GAP)));

    let corner = Corner::of(at(20.0, 10.0), WINDOW);
    assert_eq!(corner.point(), UnitPoint::TOP_LEFT);
    assert_eq!(corner.moved(300.0, WINDOW), (20.0, 40.0 + GAP));

    let corner = Corner::of(at(20.0, 760.0), WINDOW);
    assert_eq!(corner.point(), UnitPoint::BOTTOM_LEFT);
    let corner = Corner::of(at(900.0, 10.0), WINDOW);
    assert_eq!(corner.point(), UnitPoint::TOP_RIGHT);
}

#[test]
fn a_popup_is_inside_of_a_narrow_window() {
    let corner = Corner::of(at(550.0, 760.0), WINDOW);
    let (x, _) = corner.moved(700.0, WINDOW);
    assert_eq!(x, -(WINDOW.width - 700.0 - MARGIN));
    let (x, _) = corner.moved(1200.0, WINDOW);
    assert_eq!(x, 0.0);
}
