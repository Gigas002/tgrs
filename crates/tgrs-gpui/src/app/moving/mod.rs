//! Stickers and GIFs that move: the frames of the player as pictures of GPUI, which have the
//! window drawn anew when they change.

use std::sync::{Arc, Mutex, PoisonError};

use gpui::RenderImage;
use tgrs_app::player::{Frame, Screen, Stage};
use tgrs_gpui_ui::atoms::picture;
use tokio::sync::Notify;

#[cfg(all(test, feature = "playback"))]
mod tests;

/// The last frame of a sticker or GIF.
pub(super) struct Moving {
    frame: Mutex<Option<Arc<RenderImage>>>,
    /// Tells that there is another one.
    news: Arc<Notify>,
}

impl Moving {
    /// The frame to show now, if there is one yet.
    pub(super) fn frame(&self) -> Option<Arc<RenderImage>> {
        let frame = self.frame.lock().unwrap_or_else(PoisonError::into_inner);
        frame.clone()
    }
}

impl Screen for Moving {
    fn show(&self, frame: Frame) {
        // GPUI forgets the one before when nobody has it any more
        let next = picture::of_pixels(frame.width, frame.height, frame.rgba);
        *self.frame.lock().unwrap_or_else(PoisonError::into_inner) = next;
        self.news.notify_one();
    }
}

/// What moves in the window, which tells `news` of each frame.
pub(super) fn stage(news: Arc<Notify>) -> Stage<Moving> {
    Stage::new(move || Moving {
        frame: Mutex::default(),
        news: Arc::clone(&news),
    })
}
