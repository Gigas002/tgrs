//! A dot after how long a voice or round video message is: nobody has played it.

use gpui::{Div, Pixels, Rgba, div, prelude::*, px};

/// How large it is.
const SIZE: Pixels = px(7.0);
/// How far it is from the words.
const SKIP: Pixels = px(5.0);
/// How far its middle is under that of the words, twice.
const DOWN: Pixels = px(1.0);

/// `words`, and a dot of this color after them, if there is one.
pub fn with_dot(words: Div, dot: Option<Rgba>) -> Div {
    let Some(color) = dot else { return words };
    let dot = div().flex_none().size(SIZE).mt(DOWN).rounded_full();
    let row = div().flex().items_center().gap(SKIP).min_w_0();
    row.child(words).child(dot.bg(color))
}
