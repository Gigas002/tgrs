//! Pictures in a box of a given size.

use rune::{El, Pixels, SurfaceFit, el};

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
