//! A switch, for something that is on or off.

use gpui::{Div, div, prelude::*, px};

use crate::tokens::NightPalette as P;

/// Its size.
const SIZE: (f32, f32) = (34.0, 20.0);
/// The size of what the knob moves on.
const TRACK: (f32, f32) = (28.0, 14.0);
/// Width of the knob.
const KNOB: f32 = 18.0;

/// A switch as it is while what it stands for is `on`; it is the row it is in that is
/// pressed. Its measures are those of Telegram Desktop's `defaultToggle`.
pub fn switch(on: bool) -> Div {
    let color = if on { P::option_on() } else { P::option_off() };
    let ((width, height), (track, thick)) = (SIZE, TRACK);
    let right = if on { track - thick } else { 0.0 };
    let place = |shown: Div, x, y| shown.absolute().left(px(x)).top(px(y)).rounded_full();
    let shown = div().w(px(track)).h(px(thick)).bg(color);
    let track = place(shown, (width - track) / 2.0, (height - thick) / 2.0);
    let shown = div().size(px(KNOB)).bg(P::surface());
    let knob = place(shown, 1.0 + right, (height - KNOB) / 2.0);
    div()
        .relative()
        .flex_shrink_0()
        .w(px(width))
        .h(px(height))
        .child(track)
        .child(knob.border_2().border_color(color))
}
