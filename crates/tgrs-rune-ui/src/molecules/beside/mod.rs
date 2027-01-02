//! The buttons beside a message and at its corners, for what its menu does, too.

use rune::{El, ScrollSpec, col, el, text::measure};

use super::{
    reaction_strip::{EMOJI, tile},
    sliding,
};
use crate::{
    atoms::{button::pressable, label::text, ripple::ripple},
    icons::icon,
    tokens::{NightPalette as P, Typeface},
};

/// How large the round button is, and what is on it.
const SHARE: [f32; 2] = [31.0, 24.0];
/// How far it is beside the bubble.
const LEFT: f32 = 13.0;
/// How far it is over the lower edge of that, if this is high enough.
const BOTTOM: f32 = 5.0;

/// The button to react, and how large the emoji on it is.
const REACT: [f32; 2] = [36.0, 32.0];
const REACT_IMAGE: f32 = 22.0;
/// What is seen of that until the pointer is over it.
const SMALL: f32 = 2.0 / 3.0;
/// How much higher it gets then, with more reactions in it, which are this far from each other.
pub const OPENS: f32 = 100.0;
const OPEN: f32 = REACT[1] + OPENS;
const EACH: f32 = 28.0;
/// How far its middle is beside the bubble, and over the lower edge of that.
const REACT_MIDDLE: [f32; 2] = [7.0, 9.0];
/// How high the button to reply is, and the space at the sides of its text.
const REPLY: [f32; 2] = [20.0, 6.0];
/// How far its middle is over the upper edge of the bubble.
const REPLY_MIDDLE: f32 = 2.0;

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
        .fill(P::date_pill());
    let button = ripple(button, P::file_in_wave(), size / 2.0);
    let button = button.child(icon(path, image, P::service_color()));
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

/// Where the button to react is at the lower edge of a message.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ReactAt {
    /// At the left corner of a bubble: one of the user's own.
    Left,
    /// At its right corner.
    Right,
    /// There, beside a [`share_button`].
    BesideShare,
    /// On what has no bubble, this far from its right.
    On(f32),
}

impl ReactAt {
    /// From the left of the message, and from its right.
    fn sides(self) -> [Option<f32>; 2] {
        let over = -REACT[0] / 2.0;
        match self {
            Self::Left => [Some(over - REACT_MIDDLE[0]), None],
            Self::Right => [None, Some(over - REACT_MIDDLE[0])],
            Self::BesideShare => [None, Some(over)],
            Self::On(right) => [None, Some(right)],
        }
    }
}

/// One of the reactions of a [`react_button`].
pub fn reaction_tile(emoji: &str) -> El {
    let shown = text(emoji, REACT_IMAGE * EMOJI, P::text_primary());
    tile([REACT[0], EACH], emoji, shown).shrink_by(0.0)
}

/// The button to react to a message `at` that corner, to put into the message: the first of
/// `tiles`, or once it is open all of them, which are over the first one if it `opens_up`.
pub fn react_button(at: ReactAt, mut tiles: Vec<El>, is_open: bool, opens_up: bool) -> El {
    let [width, height] = REACT;
    let [top, bottom] = if opens_up {
        [None, Some(0.0)]
    } else {
        [Some(0.0), None]
    };
    let (high, scale) = if is_open {
        (OPEN, 1.0)
    } else {
        (height, SMALL)
    };
    let behind = el()
        .key("strip")
        .size(width, high)
        .radius(height / 2.0)
        .fill(P::reactions_bg());
    let behind = raised(sliding::opening(behind.scale(scale)));
    let shown = if is_open {
        let (key, spec) = if opens_up {
            tiles.reverse();
            ("up", ScrollSpec::stick_bottom())
        } else {
            ("down", ScrollSpec::default())
        };
        let tiles = col().py(height - EACH).shrink_by(0.0).children(tiles);
        let list = el().key(key).size(width, OPEN).clip_rounded(height / 2.0);
        let list = list.child(col().w_full().h_full().scroll(spec).child(tiles));
        sliding::opened(list, opens_up)
    } else {
        let first = tiles.into_iter().take(1);
        let closed = el().key("closed").size(width, height).center();
        closed.scale(scale).children(first)
    };
    let [left, right] = at.sides();
    let under = REACT_MIDDLE[1] - height / 2.0;
    let place = el().key("react").size(width, height);
    let inside = [behind, shown].map(|part| part.pin(Some(0.0), top, None, bottom));
    let place = place.children(inside);
    sliding::at_corner(place.pin(left, None, right, Some(under))).raise()
}

/// The button at the upper corner of a bubble that `says` to reply to it, to put into that.
pub fn reply_button(says: &str) -> El {
    let [height, side] = REPLY;
    let font = Typeface::time();
    let width = measure(says, &[], font, None).0 + 2.0 * side;
    let button = pressable(el().size(width, height).center())
        .label(says)
        .radius(height / 2.0)
        .fill(P::reactions_bg())
        .child(text(says, font, P::meta_in()));
    // It ends where the button to react would, and then half of itself before that
    let right = width / 2.0 - REACT_MIDDLE[0] - REACT[0] / 2.0;
    let top = -REPLY_MIDDLE - height / 2.0;
    let button = raised(button.key("answer")).pin(None, Some(top), Some(right), None);
    sliding::at_corner(button).raise()
}

/// A button that is over other messages.
fn raised(button: El) -> El {
    button.shadow(1.0, 6.0, P::bg().alpha(0.5))
}
