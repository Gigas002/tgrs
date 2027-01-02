use gpui::{Edges, px, size};

use super::room;

#[test]
fn the_app_has_what_the_frame_leaves() {
    let window = size(px(800.0), px(600.0));
    let none = Edges::default();
    assert_eq!(room(window, none, px(0.0)), window);
    assert_eq!(room(window, none, px(24.0)), size(px(800.0), px(576.0)));
    // A line comes with each shadow
    let floating = Edges::all(px(20.0));
    assert_eq!(room(window, floating, px(24.0)), size(px(758.0), px(534.0)));
    let at_the_left = Edges {
        right: px(20.0),
        ..none
    };
    assert_eq!(
        room(window, at_the_left, px(0.0)),
        size(px(779.0), px(600.0))
    );
}

#[test]
fn a_tiny_window_has_no_room_and_not_less() {
    let window = size(px(30.0), px(30.0));
    let room = room(window, Edges::all(px(20.0)), px(24.0));
    assert_eq!(room, size(px(0.0), px(0.0)));
}
