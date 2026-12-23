//! The round picture of a person or a chat.

use rune::{Color, El, Pixels, el};

use super::{label::strong, picture::cover};
use crate::{icons::icon, tokens::NightPalette as P};

/// Width of the dot of someone online.
const DOT: f32 = 11.0;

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
    /// The circle's color.
    pub color: Color,
    /// It has the dot of someone online.
    pub online: bool,
}

/// An avatar `size` wide.
pub fn avatar(avatar: Avatar<'_>, size: f32) -> El {
    let circle = el().size(size, size).radius(size / 2.0).center();
    let shown = match avatar.face {
        Face::Text(words) => {
            circle
                .fill(avatar.color)
                .child(strong(words, size * 0.36, P::on_accent()))
        }
        Face::Picture(pixels) => cover(pixels, size, size, size / 2.0),
        Face::Icon(path, color) => circle
            .fill(avatar.color)
            .child(icon(path, size / 2.0, color)),
    };
    let shown = shown.a11y_hidden();
    if !avatar.online {
        return shown;
    }
    let dot = el()
        .size(DOT, DOT)
        .radius(DOT / 2.0)
        .fill(P::online())
        .border(2.0, P::surface())
        .absolute(size - DOT, size - DOT);
    shown.child(dot)
}
