//! How things move.

use std::cell::Cell;

/// What a theme sets for what moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Motion {
    /// The ring that turns while something is waited for grows and shrinks.
    pub breathing_spinner: bool,
    /// Floating notices fade in, and out more slowly.
    pub fading_notices: bool,
    /// What is only there at times in a chat slides to its place.
    pub sliding_chat: bool,
}

thread_local! {
    /// Rune builds what it draws on one thread.
    static MOTION: Cell<Motion> = const {
        Cell::new(Motion {
            breathing_spinner: false,
            fading_notices: false,
            sliding_chat: false,
        })
    };
}

impl Motion {
    /// What is drawn afterwards on the same thread moves like this.
    pub fn install(self) {
        MOTION.set(self);
    }

    /// What the theme asks for.
    pub fn get() -> Self {
        MOTION.get()
    }
}
