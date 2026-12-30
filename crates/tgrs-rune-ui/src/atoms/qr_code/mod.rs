//! A QR code on a white plate, for every screen that shows one.

use rune::{Color, El, Pixels, el};

use super::picture::contain;

/// `code`, a picture with its quiet zone, `side` wide and high; an empty plate until it is
/// there. It stays white in every theme, as scanners expect it.
pub fn qr_code(code: Option<&Pixels>, side: f32) -> El {
    let code = match code {
        Some(code) => contain(code, side, side, 0.0),
        None => el().size(side, side),
    };
    el().padding(10.0)
        .radius(12.0)
        .fill(Color::WHITE)
        .child(code)
        .self_center()
}
