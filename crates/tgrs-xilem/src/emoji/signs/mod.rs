//! The pictures in fonts.

use std::{collections::HashMap, io::Cursor, sync::Arc};

use png::{ColorType, Decoder, Transformations};
use skrifa::{
    FontRef, GlyphId, MetadataProvider,
    bitmap::{BitmapData, BitmapGlyph, Origin},
    instance::Size,
    raw::TableProvider,
};
use xilem::{
    Blob,
    masonry::{
        kurbo::Affine,
        parley::FontData,
        peniko::{ImageAlphaType, ImageData, ImageFormat},
    },
};

#[cfg(test)]
mod tests;

/// How many signs are kept, each a few kilobytes at the usual sizes of text.
const KEPT: usize = 1024;

/// A sign of a font.
#[derive(Debug, Clone)]
pub(super) enum Sign {
    /// It has an outline, or nothing to see.
    Outline,
    /// It is a picture.
    Picture {
        /// It itself.
        image: ImageData,
        /// From its pixels to where it is from the start of the sign, one em being 1.
        place: Affine,
    },
    /// It is a picture that can't be read.
    Broken,
}

/// A font: its file, and which of the fonts in there.
type Font = (u64, u32);

/// The signs of the fonts that have been drawn.
#[derive(Debug, Default)]
pub(super) struct Signs {
    /// Whether the signs of a font are pictures.
    fonts: HashMap<Font, bool>,
    /// The signs, by their number and how often they were halved.
    signs: HashMap<(Font, u32, u32), Sign>,
}

fn key(font: &FontData) -> Font {
    (font.data.id(), font.index)
}

fn read(font: &FontData) -> Option<FontRef<'_>> {
    FontRef::from_index(font.data.as_ref(), font.index).ok()
}

impl Signs {
    /// Whether signs of `font` are pictures, and it doesn't have them as colored outlines too.
    pub(super) fn are_in(&mut self, font: &FontData) -> bool {
        *self.fonts.entry(key(font)).or_insert_with(|| {
            read(font).is_some_and(|font| !font.bitmap_strikes().is_empty() && font.colr().is_err())
        })
    }

    /// The sign `glyph` of `font` where one em is `size` pixels on the screen.
    pub(super) fn sign(&mut self, font: &FontData, glyph: u32, size: f64) -> &Sign {
        let picture = read(font).and_then(|font| {
            let strikes = font.bitmap_strikes();
            strikes.glyph_for_size(Size::new(size as f32), GlyphId::new(glyph))
        });
        let halvings = picture.as_ref().map_or(0, |picture| {
            let times = f64::from(picture.ppem_y) / size;
            times.log2().max(0.0) as u32
        });
        if self.signs.len() >= KEPT {
            self.signs.clear();
        }
        let sign = self.signs.entry((key(font), glyph, halvings));
        sign.or_insert_with(|| {
            let units = read(font).and_then(|font| Some(font.head().ok()?.units_per_em()));
            match (picture, units) {
                (Some(picture), Some(units)) => drawn(&picture, units, halvings),
                _ => Sign::Outline,
            }
        })
    }
}

/// `picture` of a font with so many `units` in an em, halved so many times: the screen would
/// leave out pixels of one that is more than twice as large as it is seen.
fn drawn(picture: &BitmapGlyph<'_>, units: u16, halvings: u32) -> Sign {
    let mut pixels = match &picture.data {
        BitmapData::Png(file) => match decoded(file) {
            Some(pixels) => pixels,
            None => return Sign::Broken,
        },
        BitmapData::Bgra(data) => {
            let rgba = data.as_chunks().0.iter().map(|&[b, g, r, a]| [r, g, b, a]);
            Pixels {
                all: rgba.collect(),
                width: picture.width as usize,
            }
        }
        // Black and white, for fonts with outlines on old screens
        BitmapData::Mask(_) => return Sign::Outline,
    };
    if pixels.width == 0 || pixels.all.is_empty() || !pixels.all.len().is_multiple_of(pixels.width)
    {
        return Sign::Broken;
    }
    let height = (pixels.all.len() / pixels.width) as f64;
    for _ in 0..halvings {
        pixels = pixels.halved();
    }
    let (units, pixel) = (f64::from(units), 1.0 / f64::from(picture.ppem_y));
    let top = match picture.placement_origin {
        Origin::TopLeft => 0.0,
        Origin::BottomLeft => height,
    };
    let left = f64::from(picture.bearing_x) / units + f64::from(picture.inner_bearing_x) * pixel;
    let up =
        f64::from(picture.bearing_y) / units + (f64::from(picture.inner_bearing_y) + top) * pixel;
    let scale = pixel * f64::from(1_u32 << halvings);
    Sign::Picture {
        place: Affine::translate((left, -up)) * Affine::scale(scale),
        image: pixels.image(),
    }
}

/// The pixels of a picture, their colors multiplied by their alpha.
struct Pixels {
    all: Vec<[u8; 4]>,
    width: usize,
}

/// The picture in a PNG `file`.
fn decoded(file: &[u8]) -> Option<Pixels> {
    let mut decoder = Decoder::new(Cursor::new(file));
    decoder.set_transformations(Transformations::normalize_to_color8() | Transformations::ALPHA);
    let mut reader = decoder.read_info().ok()?;
    let mut data = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut data).ok()?;
    data.truncate(info.buffer_size());
    let times = |color: u8, alpha: u8| {
        let color = u16::from(color) * u16::from(alpha);
        (color / 255) as u8
    };
    let premultiplied = |[r, g, b, a]: [u8; 4]| [times(r, a), times(g, a), times(b, a), a];
    let all = match info.color_type {
        ColorType::Rgba => {
            let pixels = data.as_chunks().0.iter().copied();
            pixels.map(premultiplied).collect()
        }
        ColorType::GrayscaleAlpha => {
            let pixels = data.as_chunks().0.iter().map(|&[l, a]| [l, l, l, a]);
            pixels.map(premultiplied).collect()
        }
        _ => return None,
    };
    Some(Pixels {
        all,
        width: info.width as usize,
    })
}

impl Pixels {
    /// Half as wide and as high; what is over the edge is empty.
    fn halved(&self) -> Self {
        let height = self.all.len() / self.width;
        let of = |x: usize, y: usize, part: usize| {
            let inside = x < self.width && y < height;
            let pixel = if inside {
                self.all[y * self.width + x]
            } else {
                [0; 4]
            };
            u16::from(pixel[part])
        };
        let width = self.width.div_ceil(2);
        let mut all = Vec::with_capacity(width * height.div_ceil(2));
        for y in (0..height).step_by(2) {
            for x in (0..self.width).step_by(2) {
                all.push(std::array::from_fn(|part| {
                    let four = of(x, y, part)
                        + of(x + 1, y, part)
                        + of(x, y + 1, part)
                        + of(x + 1, y + 1, part);
                    (four / 4) as u8
                }));
            }
        }
        Self { all, width }
    }

    fn image(self) -> ImageData {
        ImageData {
            width: self.width as u32,
            height: (self.all.len() / self.width) as u32,
            format: ImageFormat::Rgba8,
            alpha_type: ImageAlphaType::AlphaPremultiplied,
            data: Blob::new(Arc::new(self.all.into_flattened())),
        }
    }
}
