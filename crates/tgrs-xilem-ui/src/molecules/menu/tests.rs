use xilem::masonry::kurbo::{Point, Rect, Size};

use super::{GAP, MARGIN, beside, under};

const WINDOW: Size = Size::new(1000.0, 800.0);
const MENU: Size = Size::new(200.0, 300.0);

fn at(x: f64, y: f64) -> Rect {
    Rect::from_origin_size((x, y), (40.0, 30.0))
}

#[test]
fn a_menu_is_under_what_it_is_of() {
    let corner = under(at(100.0, 50.0), MENU, WINDOW);
    assert_eq!(corner, Point::new(100.0, 80.0 + GAP));
}

#[test]
fn a_menu_without_space_under_it_is_over_it() {
    let corner = under(at(100.0, 700.0), MENU, WINDOW);
    assert_eq!(corner, Point::new(100.0, 700.0 - GAP - MENU.height));
}

#[test]
fn all_of_a_menu_is_in_the_window() {
    let corner = under(at(950.0, 50.0), MENU, WINDOW);
    assert_eq!(corner.x, WINDOW.width - MENU.width - MARGIN);
    // Neither over it nor under it is enough space
    let high = Size::new(200.0, 700.0);
    let corner = under(at(100.0, 400.0), high, WINDOW);
    assert_eq!(corner.y, WINDOW.height - high.height - MARGIN);
    // The top of what is higher than the window
    let higher = Size::new(200.0, 900.0);
    assert_eq!(under(at(100.0, 400.0), higher, WINDOW).y, MARGIN);
}

#[test]
fn a_menu_beside_an_entry_is_where_the_space_is() {
    let entry = |x| Rect::from_origin_size((x, 100.0), (200.0, 34.0));
    let right = beside(entry(300.0), MENU, WINDOW);
    assert_eq!(right, Point::new(500.0, 100.0));
    let left = beside(entry(700.0), MENU, WINDOW);
    assert_eq!(left, Point::new(500.0, 100.0));
}
