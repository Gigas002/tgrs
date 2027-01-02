//! A QR code on a white plate, for every screen that shows one.

use rune::{Color, El, Pixels, el};

use super::picture::contain;
use crate::{icons::icon, tokens::NightPalette as P};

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
pub fn qr_code(code: Option<&Pixels>, plate: Plate, mark: Option<El>) -> El {
    let side = plate.picture;
    let code = match code {
        Some(code) => contain(code, side, side, 0.0),
        None => el().size(side, side),
    };
    el().padding(plate.padding)
        .radius(plate.radius)
        .fill(Color::WHITE)
        .child(code.center().children(mark))
        .self_center()
}

/// The SVG at `path` in the middle of a disc `size` wide, to put over a code.
pub fn disc(path: &str, size: f32) -> El {
    /// How much of the disc the icon has.
    const ICON: f32 = 0.68;

    el().size(size, size)
        .radius(size / 2.0)
        .center()
        .fill(P::qr_mark())
        .child(icon(path, size * ICON, P::on_accent()))
}
