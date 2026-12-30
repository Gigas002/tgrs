//! A switch, for something that is on or off.

use rune::{El, el};

use crate::tokens::NightPalette as P;

/// Its size.
const SIZE: (f32, f32) = (34.0, 20.0);
/// The size of what the knob moves on.
const TRACK: (f32, f32) = (28.0, 14.0);
/// Width of the knob.
const KNOB: f32 = 18.0;

/// A switch as it is while what it stands for is `on`; it is the row it is in that is
/// pressed. Its measures are those of Telegram Desktop's `defaultToggle`.
pub fn switch(on: bool) -> El {
    let color = if on { P::option_on() } else { P::option_off() };
    let ((width, height), (track, thick)) = (SIZE, TRACK);
    let right = if on { track - thick } else { 0.0 };
    let track = el()
        .w(track)
        .h(thick)
        .radius(thick / 2.0)
        .fill(color)
        .absolute((width - track) / 2.0, (height - thick) / 2.0);
    let knob = el()
        .key("knob")
        .size(KNOB, KNOB)
        .radius(KNOB / 2.0)
        .fill(P::surface())
        .border(2.0, color)
        .absolute(1.0 + right, (height - KNOB) / 2.0);
    el().w(width)
        .h(height)
        .shrink_by(0.0)
        .a11y_hidden()
        .child(track)
        .child(knob)
}
