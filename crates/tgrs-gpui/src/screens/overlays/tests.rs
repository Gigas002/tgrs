use gpui::px;

use super::{Height, height};

#[test]
fn a_box_is_as_high_as_the_theme_says() {
    let window = px(800.);
    assert_eq!(
        height(px(520.), px(0.), window, true),
        Height::Always(px(520.))
    );
    // Settings while signing in are only a few lines
    assert_eq!(
        height(px(520.), px(0.), window, false),
        Height::AtMost(px(520.))
    );
    // Without a height, what is over the box is free under it as well
    assert_eq!(
        height(px(0.), px(33.), window, true),
        Height::AtMost(px(734.))
    );
    assert_eq!(
        height(px(0.), px(0.), window, true),
        Height::AtMost(px(760.))
    );
}
