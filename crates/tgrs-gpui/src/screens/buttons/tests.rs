use super::*;

#[test]
fn the_picker_opens_into_the_window() {
    let corner = picker_corner(Panel::Composer, Side::Bottom, true);
    assert!(matches!(corner, Anchor::BottomRight));
    let corner = picker_corner(Panel::Header, Side::Top, false);
    assert!(matches!(corner, Anchor::TopLeft));
    let corner = picker_corner(Panel::Folders, Side::Left, true);
    assert!(matches!(corner, Anchor::BottomLeft));
    let corner = picker_corner(Panel::Folders, Side::Right, false);
    assert!(matches!(corner, Anchor::TopRight));
}
