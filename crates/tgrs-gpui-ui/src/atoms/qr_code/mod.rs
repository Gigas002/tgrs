//! A QR code on a white plate, for every screen that shows one.

use std::sync::Arc;

use gpui::{AnyElement, Div, Image, div, img, prelude::*, px, white};

use super::button::icon;
use crate::tokens::NightPalette as P;

/// The plate of a code, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plate {
    /// Width and height of the code's picture.
    pub picture: f32,
    /// From the picture to the plate's edge.
    pub padding: f32,
    /// The plate's corners.
    pub radius: f32,
}

/// `code`, a picture, on its plate with the `mark` over its middle; an empty plate until it
/// is there. It stays white in every theme, as scanners expect it.
pub fn qr_code(code: Option<Arc<Image>>, plate: Plate, mark: Option<AnyElement>) -> Div {
    let side = px(plate.picture);
    let over = |mark| {
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(mark)
    };
    div()
        .p(px(plate.padding))
        .rounded(px(plate.radius))
        .bg(white())
        .child(
            div()
                .relative()
                .size(side)
                .children(code.map(|code| img(code).size(side)))
                .children(mark.map(over)),
        )
}

/// The SVG at `path` in the middle of a disc `size` wide, to put over a code.
pub fn disc(path: &'static str, size: f32) -> Div {
    /// How much of the disc the icon has.
    const ICON: f32 = 0.68;

    div()
        .size(px(size))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(P::qr_mark())
        .child(icon(path, size * ICON, P::on_accent()))
}
