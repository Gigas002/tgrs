//! The buttons beside a message, for what its menu does, too.

use gpui::{Div, ElementId, Pixels, Stateful, div, prelude::*, px};

use crate::{atoms::button::icon, tokens::NightPalette as P};

/// How large the round button is, and what is on it.
const SHARE: [Pixels; 2] = [px(31.0), px(24.0)];
/// How far it is beside the bubble.
const LEFT: Pixels = px(13.0);
/// How far it is over the lower edge of that, if this is high enough.
const BOTTOM: Pixels = px(5.0);

/// A round button beside a bubble, which ends `above` the bottom of the row both are in, with the
/// SVG at `path` on it. It is in something as high as the row, for `press` to add what the button
/// itself does.
pub fn share_button(
    id: impl Into<ElementId>,
    path: &'static str,
    above: Pixels,
    press: impl FnOnce(Stateful<Div>) -> Stateful<Div>,
) -> Div {
    let [size, image] = SHARE;
    let button = div()
        .id(id)
        .size(size)
        .flex_shrink_0()
        .rounded_full()
        .bg(P::date_pill())
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .child(icon(path, image.into(), P::service_color()));
    let room = || div().flex_grow(1.0);
    div()
        .self_stretch()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .ml(LEFT)
        .mb(above)
        .child(room())
        .child(press(button))
        .child(room().max_h(BOTTOM))
}
