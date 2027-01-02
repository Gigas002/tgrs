//! The buttons beside a message and at its corners, for what its menu does, too.

use gpui::{
    App, Div, ElementId, Pixels, Role, ScrollHandle, Stateful, Window, div, prelude::*, px, size,
};

use super::reaction_strip::{emoji_in, shadow};
use crate::{
    atoms::{
        button::icon,
        label::{text, width_of},
        ripple::ripple,
    },
    tokens::{NightPalette as P, Typeface},
};

/// How large the round button is, and what is on it.
const SHARE: [Pixels; 2] = [px(31.0), px(24.0)];
/// How far it is beside the bubble.
const LEFT: Pixels = px(13.0);
/// How far it is over the lower edge of that, if this is high enough.
const BOTTOM: Pixels = px(5.0);

/// The button to react, and how large the emoji on it is.
const REACT: [Pixels; 2] = [px(36.0), px(32.0)];
const REACT_IMAGE: Pixels = px(22.0);
/// What is seen of that until the pointer is over it.
const SMALL: f32 = 2.0 / 3.0;
/// How much higher it gets then, with more reactions in it, which are this far from each other.
pub const OPENS: Pixels = px(100.0);
const EACH: Pixels = px(28.0);
/// How far its middle is beside the bubble, and over the lower edge of that.
const REACT_MIDDLE: [Pixels; 2] = [px(7.0), px(9.0)];
/// How high the button to reply is, and the space at the sides of its text.
const REPLY: [Pixels; 2] = [px(20.0), px(6.0)];
/// How far its middle is over the upper edge of the bubble.
const REPLY_MIDDLE: Pixels = px(2.0);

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
        .children(ripple(P::file_in_wave(), size / 2.0))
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
    On(Pixels),
}

/// The button to react to a message.
pub struct ReactButton<'a> {
    /// Where it is.
    pub at: ReactAt,
    /// What one can react with. The first is on the button.
    pub emoji: &'a [&'static str],
    /// How much of it is there, from 0 to 1.
    pub shown: f32,
    /// How far it is open, so that all of them are seen.
    pub open: f32,
    /// It opens up, and not down.
    pub opens_up: bool,
    /// Where those are scrolled to.
    pub scroll: &'a ScrollHandle,
}

/// That button, to put into the message; `press` adds what each emoji does.
pub fn react_button(
    id: impl Into<ElementId>,
    button: ReactButton<'_>,
    press: impl Fn(Stateful<Div>, &'static str) -> Stateful<Div>,
) -> Stateful<Div> {
    let [width, height] = REACT;
    let (open, opens_up) = (button.open, button.opens_up);
    let opened = OPENS * open;
    let scale = SMALL + (1.0 - SMALL) * open;
    let [beside, over] = REACT.map(|side| side * (1.0 - scale) / 2.0);
    let tile = |emoji: &'static str, scale: f32| {
        let space = size(width, EACH);
        press(emoji_in(emoji, space, REACT_IMAGE * scale, emoji), emoji)
    };
    let strip = div()
        .absolute()
        .left(beside)
        .right(beside)
        .top(over)
        .bottom(over)
        .rounded(height * scale / 2.0)
        .bg(P::reactions_bg())
        .shadow(vec![shadow()])
        .overflow_hidden();
    let strip = if open > 0.0 {
        // They stay where they are while it opens around them
        let list = div()
            .id("reactions")
            .absolute()
            .left(-beside)
            .w(width)
            .h(height + OPENS)
            .py(height - EACH)
            .overflow_y_scroll()
            .track_scroll(button.scroll)
            .flex()
            .flex_col();
        let tiles = button.emoji.iter().map(|emoji| tile(emoji, 1.0));
        strip.child(if opens_up {
            list.bottom(-over).children(tiles.rev())
        } else {
            list.top(-over).children(tiles)
        })
    } else {
        let strip = strip.flex().items_center().justify_center();
        strip.children(button.emoji.first().map(|emoji| tile(emoji, scale)))
    };
    let place = div()
        .id(id)
        .absolute()
        .w(width)
        .h(height + opened)
        .bottom(REACT_MIDDLE[1] - height / 2.0 - if opens_up { px(0.0) } else { opened })
        .opacity(button.shown)
        .occlude()
        .child(strip);
    match button.at {
        ReactAt::Left => place.left(-width / 2.0 - REACT_MIDDLE[0]),
        ReactAt::Right => place.right(-width / 2.0 - REACT_MIDDLE[0]),
        ReactAt::BesideShare => place.right(-width / 2.0),
        ReactAt::On(right) => place.right(right),
    }
}

/// The button at the upper corner of a bubble that `says` to reply to it, to put into that;
/// `shown` of it is there, from 0 to 1. Only while a window lays out what is in it.
pub fn reply_button(
    id: impl Into<ElementId>,
    says: &'static str,
    shown: f32,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let [height, side] = REPLY;
    let words = || text(says, Typeface::time(), P::meta_in());
    let width = width_of(words(), window, cx) + side * 2.0;
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(says)
        .absolute()
        .top(-REPLY_MIDDLE - height / 2.0)
        // It ends where the button to react would, and then half of itself before that
        .right(width / 2.0 - REACT_MIDDLE[0] - REACT[0] / 2.0)
        .w(width)
        .h(height)
        .rounded(height / 2.0)
        .bg(P::reactions_bg())
        .shadow(vec![shadow()])
        .opacity(shown)
        .occlude()
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .child(words())
}
