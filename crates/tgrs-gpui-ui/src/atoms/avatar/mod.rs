//! The round picture of a person or a chat.

use std::path::PathBuf;

use gpui::{
    Div, FontWeight, ObjectFit, Rgba, SharedString, div, img, linear_color_stop, linear_gradient,
    prelude::*, px,
};

use super::button::icon;
use crate::tokens::{NightPalette as P, Size};

/// Width of the ring around the dot of someone online.
const RING: f32 = 2.0;

/// What the circle shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Face {
    /// Initials, or another short text.
    Text(SharedString),
    /// The picture in this file.
    Picture(PathBuf),
    /// The SVG at this path, in this color.
    Icon(&'static str, Rgba),
}

impl Face {
    /// The picture at `path`, or the `initials` when there is none.
    pub fn of(path: Option<PathBuf>, initials: impl Into<SharedString>) -> Self {
        path.map_or_else(|| Self::Text(initials.into()), Self::Picture)
    }
}

/// An avatar.
#[derive(Debug, Clone, PartialEq)]
pub struct Avatar {
    /// What it shows.
    pub face: Face,
    /// The circle's colors at its top and its bottom.
    pub colors: [Rgba; 2],
    /// The dot of someone online and the ring around it, if they are.
    pub dot: Option<[Rgba; 2]>,
}

/// The usual dot of someone who is `online`.
pub fn dot(online: bool) -> Option<[Rgba; 2]> {
    online.then(|| [P::online(), P::surface()])
}

/// An avatar `size` wide.
pub fn avatar(avatar: Avatar, size: f32) -> Div {
    let circle = div()
        .relative()
        .size(px(size))
        .flex_shrink_0()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center();
    let [top, bottom] = avatar.colors;
    let filled = |circle: Div| {
        if top == bottom {
            circle.bg(top)
        } else {
            let stops = [linear_color_stop(top, 0.0), linear_color_stop(bottom, 1.0)];
            let [top, bottom] = stops;
            circle.bg(linear_gradient(180.0, top, bottom))
        }
    };
    let shown = match avatar.face {
        Face::Text(words) => filled(circle)
            .text_color(P::on_accent())
            .font_weight(FontWeight::SEMIBOLD)
            .text_size(size * Size::avatar_letters())
            .child(words),
        Face::Picture(path) => {
            let picture = img(path).size(px(size)).rounded_full();
            circle.child(picture.object_fit(ObjectFit::Cover))
        }
        Face::Icon(path, color) => filled(circle).child(icon(path, size / 2.0, color)),
    };
    let Some([dot_color, ring]) = avatar.dot else {
        return shown;
    };
    let inner = div().size(Size::online_size()).rounded_full().bg(dot_color);
    let dot = div()
        .absolute()
        .bottom_0()
        .right(Size::online_right() - px(RING))
        .p(px(RING))
        .rounded_full()
        .bg(ring)
        .child(inner);
    shown.child(dot)
}
