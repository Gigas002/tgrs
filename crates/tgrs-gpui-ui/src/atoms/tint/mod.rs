//! Pictures with a color over them where they aren't transparent, which GPUI can't draw: they are
//! other pictures.

use std::{
    cell::RefCell,
    rc::Rc,
    sync::{Arc, Weak},
};

use gpui::{ImageSource, ImgResourceLoader, RenderImage, Rgba};
use image::{Frame, RgbaImage};

#[cfg(test)]
mod tests;

/// How many of them are kept.
const KEPT: usize = 16;

/// One of them.
struct Tinted {
    of: Weak<RenderImage>,
    color: Rgba,
    picture: Arc<RenderImage>,
}

/// The pictures that were made, the last one last.
#[derive(Clone, Default)]
pub struct Tints(Rc<RefCell<Vec<Tinted>>>);

impl Tints {
    /// What `source` shows, with `color` over it.
    #[expect(clippy::arc_with_non_send_sync, reason = "GPUI asks for an `Arc`")]
    pub fn of(&self, source: ImageSource, color: Rgba) -> ImageSource {
        let tints = self.clone();
        ImageSource::Custom(Arc::new(move |window, cx| {
            let picture = match &source {
                ImageSource::Resource(file) => window.use_asset::<ImgResourceLoader>(file, cx)?,
                ImageSource::Render(picture) => Ok(Arc::clone(picture)),
                ImageSource::Image(file) => Ok(Arc::clone(file).use_render_image(window, cx)?),
                ImageSource::Custom(load) => load(window, cx)?,
            };
            Some(picture.map(|picture| tints.picture(&picture, color)))
        }))
    }

    /// `picture` with `color` over it, which is made once.
    fn picture(&self, picture: &Arc<RenderImage>, color: Rgba) -> Arc<RenderImage> {
        let mut all = self.0.borrow_mut();
        // The frames of what moves are seen once
        all.retain(|one| one.of.strong_count() > 0);
        let of = Arc::downgrade(picture);
        if let Some(one) = all
            .iter()
            .find(|one| one.of.ptr_eq(&of) && one.color == color)
        {
            return Arc::clone(&one.picture);
        }
        if all.len() >= KEPT {
            all.remove(0);
        }
        let made = Arc::new(tinted(picture, color));
        all.push(Tinted {
            of,
            color,
            picture: Arc::clone(&made),
        });
        made
    }
}

/// All frames of `picture` with `color` over them.
fn tinted(picture: &RenderImage, color: Rgba) -> RenderImage {
    let frames = (0..picture.frame_count()).filter_map(|at| {
        let mut pixels = picture.as_bytes(at)?.to_vec();
        color_pixels(&mut pixels, color);
        let size = picture.size(at);
        let side = |side: gpui::DevicePixels| u32::try_from(side.0).ok();
        let pixels = RgbaImage::from_raw(side(size.width)?, side(size.height)?, pixels)?;
        Some(Frame::from_parts(pixels, 0, 0, picture.delay(at)))
    });
    RenderImage::new(frames.collect::<Vec<_>>())
}

/// Puts `color` over `pixels`, each of which is blue, green, red, and how much of it is seen.
fn color_pixels(pixels: &mut [u8], color: Rgba) {
    let over = [color.b, color.g, color.r].map(|part| part * color.a * 255.0);
    for [blue, green, red, _] in pixels.as_chunks_mut::<4>().0 {
        for (part, over) in [blue, green, red].into_iter().zip(over) {
            *part = f32::from(*part).mul_add(1.0 - color.a, over).round() as u8;
        }
    }
}
