//! The line around a box.

use gpui::{Div, Pixels, Rgba, div, prelude::*};

/// A line in `color` around what this is put in last, whose corners have this `radius`. It
/// takes no space there.
pub fn frame(radius: Pixels, color: Rgba) -> Div {
    let whole = div().absolute().inset_0().rounded(radius);
    whole.border_1().border_color(color)
}
