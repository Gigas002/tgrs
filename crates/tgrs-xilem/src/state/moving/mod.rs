//! Stickers and GIFs that move: the frames of the player as pictures of Xilem, for the widgets
//! that show them to be told of each.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use tgrs_app::player::{Frame, Screen, Stage};
use tokio::sync::watch;
use xilem::{
    Blob, ImageBrush, ImageFormat,
    peniko::{ImageAlphaType, ImageData},
};

#[cfg(all(test, feature = "playback"))]
mod tests;

/// What the event loop knows of the window.
pub struct Seen {
    /// Somebody works in it.
    active: AtomicBool,
    /// How many pixels of the display one of the window is, as the bits of an `f32`.
    scale: AtomicU32,
}

impl Default for Seen {
    fn default() -> Self {
        Self {
            active: AtomicBool::new(true),
            scale: AtomicU32::new(1.0_f32.to_bits()),
        }
    }
}

impl Seen {
    pub fn set_active(&self, active: bool) {
        self.active.store(active, Ordering::Relaxed);
    }

    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::Relaxed)
    }

    pub fn set_scale(&self, scale: f64) {
        self.scale
            .store((scale as f32).to_bits(), Ordering::Relaxed);
    }

    pub fn scale(&self) -> f32 {
        f32::from_bits(self.scale.load(Ordering::Relaxed))
    }
}

/// The last frame of a sticker or GIF, once there is one.
pub struct Moving(watch::Sender<Option<ImageBrush>>);

impl Moving {
    /// Each frame from now on, and the last one.
    pub fn frames(&self) -> watch::Receiver<Option<ImageBrush>> {
        self.0.subscribe()
    }
}

impl Screen for Moving {
    fn show(&self, frame: Frame) {
        self.0.send_replace(Some(ImageBrush::new(ImageData {
            data: Blob::from(frame.rgba),
            format: ImageFormat::Rgba8,
            alpha_type: ImageAlphaType::Alpha,
            width: frame.width,
            height: frame.height,
        })));
    }
}

/// What moves in the window.
pub fn stage() -> Stage<Moving> {
    Stage::new(|| Moving(watch::Sender::new(None)))
}
