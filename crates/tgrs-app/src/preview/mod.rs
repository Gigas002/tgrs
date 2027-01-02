//! The tiny picture that comes with a message, for as long as the one it stands for isn't loaded.

use crate::session::view_model::decode_base64;

#[cfg(all(test, feature = "media-preview"))]
mod tests;

/// The file of the tiny picture in `base64`, made larger so that a toolkit that draws it over a
/// whole message has little to make up between its pixels, and `blurred` if it is to be. Without
/// the feature `media-preview`, if it can't be read, and if it can be seen through (a JPEG can't),
/// it is as it came.
pub fn enlarged(base64: &str, blurred: bool) -> Option<Vec<u8>> {
    let file = decode_base64(base64)?;
    #[cfg(feature = "media-preview")]
    let file = larger(&file, blurred).unwrap_or(file);
    #[cfg(not(feature = "media-preview"))]
    let _ = blurred;
    Some(file)
}

#[cfg(feature = "media-preview")]
fn larger(file: &[u8], blurred: bool) -> Option<Vec<u8>> {
    use image::{codecs::jpeg::JpegEncoder, imageops};

    /// Its longer side then.
    const SIDE: u32 = 160;
    const QUALITY: u8 = 90;

    let picture = image::load_from_memory(file).ok()?;
    if picture.color().has_alpha() {
        return None;
    }
    let mut picture = picture.into_rgb8();
    if blurred {
        picture = blur(&picture);
    }
    let (width, height) = picture.dimensions();
    let longer = width.max(height);
    if longer == 0 {
        return None;
    }
    if longer < SIDE {
        let side = |side: u32| (side * SIDE / longer).max(1);
        let smooth = imageops::FilterType::Triangle;
        picture = imageops::resize(&picture, side(width), side(height), smooth);
    }
    let mut file = Vec::new();
    let encoder = JpegEncoder::new_with_quality(&mut file, QUALITY);
    picture.write_with_encoder(encoder).ok()?;
    Some(file)
}

/// `picture` with every pixel mixed with the three around it on each side, the nearer the more,
/// as Telegram Desktop's `Images::Blur` does.
#[cfg(feature = "media-preview")]
fn blur(picture: &image::RgbImage) -> image::RgbImage {
    const WEIGHTS: [u32; 7] = [1, 2, 3, 4, 3, 2, 1];

    let across = |from: &image::RgbImage, [dx, dy]: [i64; 2]| {
        let (width, height) = from.dimensions();
        let near = |at: u32, by: i64, end: u32| {
            let at = (i64::from(at) + by).clamp(0, i64::from(end) - 1);
            u32::try_from(at).unwrap_or_default()
        };
        image::RgbImage::from_fn(width, height, |x, y| {
            let mut sums = [0; 3];
            for (weight, by) in WEIGHTS.into_iter().zip(-3..) {
                let pixel = from.get_pixel(near(x, dx * by, width), near(y, dy * by, height));
                for (sum, part) in sums.iter_mut().zip(pixel.0) {
                    *sum += weight * u32::from(part);
                }
            }
            let all: u32 = WEIGHTS.iter().sum();
            image::Rgb(sums.map(|sum| u8::try_from((sum + all / 2) / all).unwrap_or(u8::MAX)))
        })
    };
    across(&across(picture, [1, 0]), [0, 1])
}
