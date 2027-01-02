//! A bar whose content makes way for another.

use gpui::{Div, Pixels, div, prelude::*};

/// `place`, a bar that is `high`, while `above` comes into it from over it or goes there: that is
/// `over` its place, of the height. `under` is right under that.
pub fn making_way(
    place: Div,
    high: Pixels,
    over: f32,
    above: impl FnOnce(Div) -> Div,
    under: impl FnOnce(Div) -> Div,
) -> Div {
    let inside = |from: f32| {
        let inside = div().absolute().left_0().w_full().top(high * from);
        inside.h(high).flex().items_center()
    };
    let place = place.relative().overflow_hidden();
    place
        .child(under(inside(1.0 - over)))
        .child(above(inside(-over)))
}
