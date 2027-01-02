//! The round picture of a person or a chat.

use rune::{Color, El, Pixels, el};

use super::{label::strong, picture::cover};
use crate::{
    icons::icon,
    tokens::{NightPalette as P, Size},
};

/// Width of the ring around the dot of someone online.
const RING: f32 = 2.0;

/// What the circle shows.
#[derive(Clone, Copy)]
pub enum Face<'a> {
    /// Initials, or another short text.
    Text(&'a str),
    /// A picture.
    Picture(&'a Pixels),
    /// The SVG at this path, in this color.
    Icon(&'static str, Color),
}

/// An avatar.
#[derive(Clone, Copy)]
pub struct Avatar<'a> {
    /// What it shows.
    pub face: Face<'a>,
    /// The circle's colors at its top and its bottom.
    pub colors: [Color; 2],
    /// The dot of someone online and the ring around it, if they are.
    pub dot: Option<[Color; 2]>,
}

/// The usual dot of someone who is `online`.
pub fn dot(online: bool) -> Option<[Color; 2]> {
    online.then(|| [P::online(), P::surface()])
}

/// An avatar `size` wide.
pub fn avatar(avatar: Avatar<'_>, size: f32) -> El {
    let circle = el().size(size, size).radius(size / 2.0).center();
    let [top, bottom] = avatar.colors;
    let filled = |circle: El| {
        if top == bottom {
            circle.fill(top)
        } else {
            circle.gradient(top, bottom)
        }
    };
    let shown = match avatar.face {
        Face::Text(words) => {
            filled(circle).child(strong(words, size * Size::avatar_letters(), P::on_accent()))
        }
        Face::Picture(pixels) => cover(pixels, size, size, size / 2.0),
        Face::Icon(path, color) => filled(circle).child(icon(path, size / 2.0, color)),
    };
    let shown = shown.a11y_hidden();
    let Some([dot_color, ring]) = avatar.dot else {
        return shown;
    };
    let dot = Size::online_size() + 2.0 * RING;
    let at = size - Size::online_size() - RING;
    let dot = el()
        .size(dot, dot)
        .radius(dot / 2.0)
        .fill(dot_color)
        .border(RING, ring)
        .absolute(at - Size::online_right(), at - 2.0);
    shown.child(dot)
}
