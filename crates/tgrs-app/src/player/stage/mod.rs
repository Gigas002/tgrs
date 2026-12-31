//! A player for the toolkits that are told anew each time what is in their window.

use std::cell::RefCell;
use std::path::Path;
use std::sync::Arc;

use super::{Player, Playing, Screen, Spot};

#[cfg(all(test, feature = "playback"))]
mod tests;

/// Something that is played, and whether it was asked for since the last [`Stage::begin`].
type Asked<S> = (Arc<Playing<S>>, bool);

/// Plays what is asked for each time that the window is drawn, and stops the rest.
pub struct Stage<S> {
    player: Player<S>,
    all: RefCell<Vec<Asked<S>>>,
}

impl<S: Screen> Stage<S> {
    /// `screen` makes what the frames of a sticker or GIF are shown on.
    pub fn new(screen: impl Fn() -> S + Send + Sync + 'static) -> Self {
        Self {
            player: Player::new(screen),
            all: RefCell::default(),
        }
    }

    /// The window is about to be drawn: what wasn't in it the last time is stopped.
    pub fn begin(&self) {
        let asked = |(_, asked): &mut Asked<S>| std::mem::take(asked);
        self.all.borrow_mut().retain_mut(asked);
    }

    /// See [`Player::play`]. It is played as long as this is called each time that the window
    /// is drawn.
    pub fn play(&self, path: &Path, size: (u32, u32), spot: Spot) -> Arc<Playing<S>> {
        let playing = self.player.play(path, size, spot);
        let mut all = self.all.borrow_mut();
        match all
            .iter_mut()
            .find(|(other, _)| Arc::ptr_eq(other, &playing))
        {
            Some((_, asked)) => *asked = true,
            None => all.push((Arc::clone(&playing), true)),
        }
        playing
    }

    /// How many are played.
    pub fn playing(&self) -> usize {
        self.all.borrow().len()
    }

    /// Lets what is among the messages, and what is in a panel over them, stand still.
    pub fn pause(&self, chat: bool, panel: bool) {
        self.player.pause(Spot::Chat, chat);
        self.player.pause(Spot::Panel, panel);
    }
}
