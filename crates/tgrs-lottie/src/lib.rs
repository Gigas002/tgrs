//! Draws the frames of Telegram's animated stickers (`.tgs`).
//!
//! A sticker is a Lottie animation, gzipped JSON of shapes and how they move. What
//! Telegram's rules for stickers allow is drawn as Telegram Desktop's engine draws it; what
//! they forbid is left out. See the `README.md`.

// TODO(#108): read stickers with `velato` once it draws all of Telegram's as they should look;
// most of this crate can go then.

use std::io::Read as _;

use flate2::read::GzDecoder;

mod model;
mod outline;
mod parse;
mod render;
mod value;

#[cfg(test)]
mod samples;
#[cfg(test)]
mod tests;

/// The largest animation, unpacked: as in Telegram Desktop.
const MAX_JSON: u64 = 2 * 1024 * 1024;

/// Why there is no picture of an animation.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The file isn't packed as a sticker is, or is cut off.
    #[error("not a sticker: {0}")]
    Unpack(#[from] std::io::Error),
    /// It is larger than any sticker.
    #[error("the animation is larger than {MAX_JSON} bytes")]
    TooLarge,
    /// What was packed isn't JSON.
    #[error("not an animation: {0}")]
    Json(#[from] serde_json::Error),
    /// The JSON has no such value, or one of no use.
    #[error("not an animation: no usable `{0}`")]
    Missing(&'static str),
}

/// An animation, ready to be drawn frame by frame.
#[derive(Debug)]
pub struct Animation {
    model: model::Model,
}

impl Animation {
    /// Reads a sticker: a `.tgs` file.
    ///
    /// # Errors
    ///
    /// When it isn't one, or is too large.
    pub fn from_tgs(file: &[u8]) -> Result<Self, Error> {
        let mut json = Vec::new();
        GzDecoder::new(file)
            .take(MAX_JSON + 1)
            .read_to_end(&mut json)?;
        Self::from_json(&json)
    }

    /// Reads a Lottie animation that isn't packed.
    ///
    /// # Errors
    ///
    /// When it isn't one, or is too large.
    pub fn from_json(json: &[u8]) -> Result<Self, Error> {
        if json.len() as u64 > MAX_JSON {
            return Err(Error::TooLarge);
        }
        Ok(Self {
            model: parse::model(json)?,
        })
    }

    /// How wide and high it is meant to be, in pixels.
    #[must_use]
    pub fn size(&self) -> (f32, f32) {
        (self.model.width, self.model.height)
    }

    /// How many frames are shown in a second.
    #[must_use]
    pub fn frame_rate(&self) -> f32 {
        self.model.frame_rate
    }

    /// How many frames it has, at least one.
    #[must_use]
    pub fn frames(&self) -> u32 {
        self.model.frames
    }

    /// Draws a frame, counted from 0, as large as fits into `width` × `height`, in the
    /// middle: `width * height * 4` bytes of RGBA, not premultiplied, transparent where
    /// nothing is. After the last frame it is the last one.
    #[must_use]
    pub fn render(&self, frame: u32, width: u32, height: u32) -> Vec<u8> {
        render::frame(&self.model, frame, width, height)
    }
}
