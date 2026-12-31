//! Pictures in a box of a given size.

use rune::{El, Image, Pixels, SurfaceFit, el};

use crate::tokens::NightPalette as P;

/// How a picture fills a space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// All of the space, cutting off what is too much.
    Cover,
    /// All of the picture is seen.
    Contain,
    /// All of the space, distorted.
    Stretch,
    /// As big as it is, again and again.
    Tile,
    /// As big as it is, in the middle.
    Center,
}

/// The whole of `pixels` in the middle of the box.
pub fn contain(pixels: &Pixels, width: f32, height: f32, radius: f32) -> El {
    fit(pixels, SurfaceFit::Fit, width, height, radius)
}

/// `pixels` over all of the box, cut where they are longer.
pub fn cover(pixels: &Pixels, width: f32, height: f32, radius: f32) -> El {
    fit(pixels, SurfaceFit::Fill, width, height, radius)
}

fn fit(pixels: &Pixels, fit: SurfaceFit, width: f32, height: f32, radius: f32) -> El {
    el().size(width, height)
        .radius(radius)
        .pixels_fit(pixels, fit)
}

/// `pixels` without a place of their own, for the window to be told when there is something in
/// them.
pub fn unseen(pixels: &Pixels) -> El {
    el().size(0.0, 0.0).absolute(0.0, 0.0).pixels(pixels)
}

/// What is over a picture of this size with these `corners`, to put in it: something in a
/// selected message only.
pub fn selected_over(width: f32, height: f32, corners: [f32; 4]) -> Option<El> {
    let over = || el().size(width, height).corners(corners);
    P::is_selected().then(|| over().fill(P::selected_picture()).absolute(0.0, 0.0))
}

/// `image` over all of the element this is put in, `opacity` of it seen; nothing until it
/// is decoded.
pub fn background(image: &Image, how: Fit, opacity: f32) -> El {
    let space = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .opacity(opacity);
    let Some([width, height]) = image.size().map(|size| size.map(|side| side as f32)) else {
        return space;
    };
    let pixels = image.pixels();
    match how {
        Fit::Cover => space.pixels_fit(pixels, SurfaceFit::Fill),
        Fit::Contain => space.pixels_fit(pixels, SurfaceFit::Fit),
        Fit::Stretch => space.pixels_fit(pixels, SurfaceFit::Stretch),
        Fit::Tile => space.pixels_tile(pixels, [width, height]),
        Fit::Center => {
            let picture = el().size(width, height).shrink_by(0.0).pixels(pixels);
            space.clip_x().clip_y().center().child(picture)
        }
    }
}
