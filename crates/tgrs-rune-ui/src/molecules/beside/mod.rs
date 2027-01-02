//! The buttons beside a message, for what its menu does, too.

use rune::{El, col, el};

use crate::{atoms::button::pressable, icons::icon, tokens::NightPalette as P};

/// How large the round button is, and what is on it.
const SHARE: [f32; 2] = [31.0, 24.0];
/// How far it is beside the bubble.
const LEFT: f32 = 13.0;
/// How far it is over the lower edge of that, if this is high enough.
const BOTTOM: f32 = 5.0;

/// A round button beside a bubble, which ends `above` the bottom of the row both are in, with the
/// SVG at `path` on it. It is as high as the row, for `press` to add what the button itself does.
pub fn share_button(
    path: &'static str,
    says: &str,
    above: f32,
    press: impl FnOnce(El) -> El,
) -> El {
    let [size, image] = SHARE;
    let button = pressable(el().size(size, size).center())
        .label(says)
        .radius(size / 2.0)
        .fill(P::date_pill())
        .child(icon(path, image, P::service_color()));
    let room = || el().grow(1.0);
    col()
        .key("beside")
        .self_stretch()
        .shrink_by(0.0)
        .ml(LEFT)
        .mb(above)
        .child(room())
        .child(press(button).key("share"))
        .child(room().max_h(BOTTOM))
}
