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

/// Where inside its parent a [`decoration`] sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    /// Upper-left corner.
    TopLeft,
    /// Upper-right corner.
    TopRight,
    /// Lower-left corner.
    BottomLeft,
    /// Lower-right corner.
    BottomRight,
    /// Centered horizontally and vertically.
    Center,
    /// Stretches across the entire parent.
    Fill,
}

/// A click-through decoration anchored inside its parent.
pub fn decoration(
    pixels: &Pixels,
    natural: Option<[f32; 2]>,
    anchor: Anchor,
    how: Fit,
    size: Option<[f32; 2]>,
    offset: [f32; 2],
    opacity: f32,
) -> El {
    let paint = |box_el: El, tile_size: Option<[f32; 2]>| match how {
        Fit::Cover => box_el.pixels_fit(pixels, SurfaceFit::Fill),
        Fit::Contain => box_el.pixels_fit(pixels, SurfaceFit::Fit),
        Fit::Stretch => box_el.pixels_fit(pixels, SurfaceFit::Stretch),
        Fit::Tile => match tile_size {
            Some([w, h]) if w > 0.0 && h > 0.0 => box_el.pixels_tile(pixels, [w, h]),
            _ => box_el.pixels_fit(pixels, SurfaceFit::Fit),
        },
        Fit::Center => match natural {
            Some([w, h]) if w > 0.0 && h > 0.0 => {
                let picture = el().size(w, h).shrink_by(0.0).pixels(pixels);
                box_el.clip_x().clip_y().center().child(picture)
            }
            _ => box_el.pixels_fit(pixels, SurfaceFit::Fit),
        },
    };
    let [ox, oy] = offset;
    match anchor {
        Anchor::Fill => {
            let space = el()
                .pin(Some(ox), Some(oy), Some(-ox), Some(-oy))
                .opacity(opacity)
                .inert();
            paint(space, size.or(natural))
        }
        Anchor::Center => {
            let Some([w, h]) = size.or(natural) else {
                return el().inert();
            };
            let picture = paint(el().size(w, h).shrink_by(0.0).opacity(opacity), natural);
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .clip_x()
                .clip_y()
                .center()
                .pl(ox.max(0.0))
                .pr((-ox).max(0.0))
                .pt(oy.max(0.0))
                .pb((-oy).max(0.0))
                .inert()
                .child(picture)
        }
        Anchor::TopLeft | Anchor::TopRight | Anchor::BottomLeft | Anchor::BottomRight => {
            let Some([w, h]) = size.or(natural) else {
                return el().inert();
            };
            let (left, top, right, bottom) = match anchor {
                Anchor::TopLeft => (Some(ox), Some(oy), None, None),
                Anchor::TopRight => (None, Some(oy), Some(-ox), None),
                Anchor::BottomLeft => (Some(ox), None, None, Some(-oy)),
                Anchor::BottomRight => (None, None, Some(-ox), Some(-oy)),
                Anchor::Center | Anchor::Fill => unreachable!(),
            };
            let box_el = el()
                .size(w, h)
                .pin(left, top, right, bottom)
                .opacity(opacity)
                .inert();
            paint(box_el, natural)
        }
    }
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
