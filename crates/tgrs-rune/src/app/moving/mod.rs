//! Stickers and GIFs that move: the frames of the player as pictures of Rune, which wake the
//! window when they change.

use std::{
    cell::RefCell,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use rune::{Pixels, Waker};
use tgrs_app::player::{Frame, Player, Playing, Screen, Spot};

#[cfg(all(test, feature = "playback"))]
mod tests;

/// The picture that the frames of a sticker or GIF are shown in.
struct Moving {
    pixels: Pixels,
    /// It has a frame.
    began: AtomicBool,
    /// Some picture has just got its first one: it takes the place of the still picture.
    news: Arc<AtomicBool>,
    wake: Waker,
}

impl Screen for Moving {
    fn show(&self, frame: Frame) {
        self.pixels.set(frame.width, frame.height, frame.rgba);
        if !self.began.swap(true, Ordering::AcqRel) {
            self.news.store(true, Ordering::Release);
            (self.wake)();
        }
    }
}

/// What moves in the window.
pub(super) struct Pictures {
    player: Player<Moving>,
    /// Those that are drawn, for each is played as long as somebody has it.
    drawn: RefCell<Vec<Arc<Playing<Moving>>>>,
    news: Arc<AtomicBool>,
}

impl Pictures {
    pub(super) fn new(wake: Waker) -> Self {
        let news = Arc::<AtomicBool>::default();
        let told = Arc::clone(&news);
        let player = Player::new(move || Moving {
            pixels: Pixels::new(),
            began: AtomicBool::new(false),
            news: Arc::clone(&told),
            wake: Arc::clone(&wake),
        });
        Self {
            player,
            drawn: RefCell::default(),
            news,
        }
    }

    /// What the file at `path` is seen in, and whether it has a frame yet. It is played as long
    /// as the picture is part of what is drawn, so one without a frame must be, too.
    pub(super) fn play(&self, path: &Path, size: (u32, u32), spot: Spot) -> (Pixels, bool) {
        let playing = self.player.play(path, size, spot);
        let moving = playing.screen();
        let shown = (moving.pixels.clone(), moving.began.load(Ordering::Acquire));
        let mut drawn = self.drawn.borrow_mut();
        if !drawn.iter().any(|other| Arc::ptr_eq(other, &playing)) {
            drawn.push(playing);
        }
        shown
    }

    /// Stops what isn't drawn any more. Call it when the window is as the last view of it.
    pub(super) fn tidy(&self) {
        // Rune shares the source of a picture among all that draw it
        let is_drawn =
            |playing: &Arc<Playing<Moving>>| Arc::strong_count(&playing.screen().pixels.source) > 1;
        self.drawn.borrow_mut().retain(is_drawn);
    }

    /// Whether something is played.
    pub(super) fn any(&self) -> bool {
        !self.drawn.borrow().is_empty()
    }

    /// Whether some picture began to move since this was asked last, so the window has to be
    /// drawn anew.
    pub(super) fn began(&self) -> bool {
        self.news.swap(false, Ordering::AcqRel)
    }

    /// Lets what is among the messages, and what is in a panel over them, stand still.
    pub(super) fn pause(&self, chat: bool, panel: bool) {
        self.player.pause(Spot::Chat, chat);
        self.player.pause(Spot::Panel, panel);
    }
}
