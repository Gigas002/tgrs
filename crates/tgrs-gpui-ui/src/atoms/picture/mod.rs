//! Pictures from files: behind other things, and drawings.

use std::{path::Path, sync::Arc};

use gpui::{
    App, Bounds, Corners, DevicePixels, Div, ImageSource, Img, ImgResourceLoader, ObjectFit,
    Pixels, RenderImage, Resource, Size, SvgSize, canvas, div, point, prelude::*, px, size,
};
use image::{Frame, RgbaImage};

use crate::tokens::NightPalette as P;

#[cfg(test)]
mod tests;

/// The most pictures [`Fit::Tile`] draws beside and over each other.
const MAX_TILES: f32 = 10_000.0;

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

/// Computes the clip bounds and painted tiles for a decoration inside `area`.
fn placed_in(
    picture: Size<Pixels>,
    area: Bounds<Pixels>,
    anchor: Anchor,
    fit: Fit,
    box_size: Option<[f32; 2]>,
    offset: [f32; 2],
) -> (Bounds<Pixels>, Vec<Bounds<Pixels>>) {
    let shift = point(px(offset[0]), px(offset[1]));
    let rect = match anchor {
        Anchor::Fill => Bounds::new(area.origin + shift, area.size),
        _ => {
            let dims = match box_size {
                Some([w, h]) => size(px(w), px(h)),
                None => picture,
            };
            let origin = match anchor {
                Anchor::TopLeft => area.origin + shift,
                Anchor::TopRight => {
                    point(area.origin.x + area.size.width - dims.width, area.origin.y) + shift
                }
                Anchor::BottomLeft => {
                    point(
                        area.origin.x,
                        area.origin.y + area.size.height - dims.height,
                    ) + shift
                }
                Anchor::BottomRight => {
                    point(
                        area.origin.x + area.size.width - dims.width,
                        area.origin.y + area.size.height - dims.height,
                    ) + shift
                }
                Anchor::Center => {
                    point(
                        area.origin.x + (area.size.width - dims.width) / 2.0,
                        area.origin.y + (area.size.height - dims.height) / 2.0,
                    ) + shift
                }
                Anchor::Fill => unreachable!(),
            };
            Bounds::new(origin, dims)
        }
    };
    let tile_picture = match (anchor, fit, box_size) {
        (Anchor::Fill, Fit::Tile, Some([w, h])) => size(px(w), px(h)),
        _ => picture,
    };
    let clip = rect.intersect(&area);
    (clip, placed(tile_picture, rect, fit))
}

/// Where a picture of size `picture` is drawn to fill `area`: once, but for [`Fit::Tile`].
fn placed(picture: Size<Pixels>, area: Bounds<Pixels>, fit: Fit) -> Vec<Bounds<Pixels>> {
    let none = |size: Size<Pixels>| size.width <= px(0.0) || size.height <= px(0.0);
    if none(picture) || none(area.size) {
        return Vec::new();
    }
    let (wide, high) = (
        area.size.width / picture.width,
        area.size.height / picture.height,
    );
    let scaled = |by: f32| size(picture.width * by, picture.height * by);
    let middle = |size| vec![Bounds::centered_at(area.center(), size)];
    match fit {
        Fit::Cover => middle(scaled(wide.max(high))),
        Fit::Contain => middle(scaled(wide.min(high))),
        Fit::Stretch => vec![area],
        Fit::Center => middle(picture),
        Fit::Tile => {
            // A picture of a few pixels would be drawn millions of times
            let tile = scaled((wide * high / MAX_TILES).sqrt().ceil().max(1.0));
            let (columns, rows) = (
                (area.size.width / tile.width).ceil() as usize,
                (area.size.height / tile.height).ceil() as usize,
            );
            let at = |column, row| {
                area.origin + point(tile.width * column as f32, tile.height * row as f32)
            };
            (0..rows)
                .flat_map(|row| (0..columns).map(move |column| (column, row)))
                .map(|(column, row)| Bounds::new(at(column, row), tile))
                .collect()
        }
    }
}

/// The picture in the file at `path` behind what its parent, which has to be `relative`,
/// draws after it; `opacity` of it is seen. Nothing until it is loaded.
pub fn background(path: &Path, fit: Fit, opacity: f32) -> Div {
    let source = Resource::Path(Arc::from(path));
    let picture = canvas(
        |_, _, _| {},
        move |area, (), window, cx| {
            let Some(Ok(image)) = window.use_asset::<ImgResourceLoader>(&source, cx) else {
                return;
            };
            let pixels = image.size(0);
            let pixels = size(px(pixels.width.0 as f32), px(pixels.height.0 as f32));
            for at in placed(pixels, area, fit) {
                // Fails only for a picture the graphics card can't take
                let _ = window.paint_image(area, at, Corners::default(), image.clone(), 0, false);
            }
        },
    );
    div()
        .absolute()
        .inset_0()
        .opacity(opacity)
        .child(picture.size_full())
}

/// Click-through decoration loaded from `path`, anchored inside its `relative` parent.
pub fn decoration(
    path: &Path,
    anchor: Anchor,
    fit: Fit,
    box_size: Option<[f32; 2]>,
    offset: [f32; 2],
    opacity: f32,
) -> Div {
    let source = Resource::Path(Arc::from(path));
    let picture = canvas(
        |_, _, _| {},
        move |area, (), window, cx| {
            let Some(Ok(image)) = window.use_asset::<ImgResourceLoader>(&source, cx) else {
                return;
            };
            let pixels = image.size(0);
            let pixels = size(px(pixels.width.0 as f32), px(pixels.height.0 as f32));
            let (clip, boxes) = placed_in(pixels, area, anchor, fit, box_size, offset);
            for at in boxes {
                let _ = window.paint_image(clip, at, Corners::default(), image.clone(), 0, false);
            }
        },
    );
    div()
        .absolute()
        .inset_0()
        .opacity(opacity)
        .child(picture.size_full())
}

/// Click-through decoration drawn from an already-decoded [`RenderImage`] frame (e.g. from
/// `tgrs_app::player`).
pub fn decoration_frame(
    image: Arc<RenderImage>,
    anchor: Anchor,
    fit: Fit,
    box_size: Option<[f32; 2]>,
    offset: [f32; 2],
    opacity: f32,
) -> Div {
    let picture = canvas(
        |_, _, _| {},
        move |area, (), window, _cx| {
            let pixels = image.size(0);
            let pixels = size(px(pixels.width.0 as f32), px(pixels.height.0 as f32));
            let (clip, boxes) = placed_in(pixels, area, anchor, fit, box_size, offset);
            for at in boxes {
                let _ = window.paint_image(clip, at, Corners::default(), image.clone(), 0, false);
            }
        },
    );
    div()
        .absolute()
        .inset_0()
        .opacity(opacity)
        .child(picture.size_full())
}

/// `picture` over all of what it is put in, which has to be `relative`. With a size of its own
/// it would still be as high as all of it is.
pub(crate) fn over(picture: Img) -> Img {
    picture.absolute().size_full()
}

/// `picture` over all of a box, cut where it is longer.
pub fn cover(picture: Img, width: Pixels, height: Pixels, radius: Pixels) -> Div {
    let picture = over(picture).rounded(radius).object_fit(ObjectFit::Cover);
    let space = div().relative().flex_shrink_0();
    space.w(width).h(height).child(picture)
}

/// What is over a picture with these `corners`, from the top left on, in the box it is put in,
/// which has to be `relative`: something in a selected message only.
pub fn selected_over(corners: [Pixels; 4]) -> Option<Div> {
    P::is_selected().then(|| {
        let [top_left, top_right, bottom_right, bottom_left] = corners;
        div()
            .absolute()
            .inset_0()
            .rounded_tl(top_left)
            .rounded_tr(top_right)
            .rounded_br(bottom_right)
            .rounded_bl(bottom_left)
            .bg(P::selected_picture())
    })
}

/// The drawing (SVG) in the file at `path`, made `width` pixels wide: `img` makes it as large as
/// the file says it is, which is often tiny. `None` for every other picture.
pub fn drawing(path: &Path, width: u32, cx: &App) -> Option<Arc<RenderImage>> {
    let bytes = std::fs::read(path).ok()?;
    let renderer = cx.svg_renderer();
    let drawing = renderer.parse_svg(&bytes).ok()?;
    let width = DevicePixels(i32::try_from(width).ok()?);
    // Only its width counts
    renderer
        .render_parsed(&drawing, SvgSize::Size(size(width, width)))
        .ok()
}

/// The picture with these pixels, four bytes for each: red, green, blue, and how much of it is
/// seen. `None` if there are too few.
pub fn of_pixels(width: u32, height: u32, mut rgba: Vec<u8>) -> Option<Arc<RenderImage>> {
    // GPUI has the colors the other way round
    for pixel in rgba.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let picture = RgbaImage::from_raw(width, height, rgba)?;
    Some(Arc::new(RenderImage::new([Frame::new(picture)])))
}

/// Reads the file at `path` again when it is next drawn.
pub fn forget(path: &Path, cx: &mut App) {
    ImageSource::Resource(Resource::Path(Arc::from(path))).remove_asset(cx);
}
