//! How things move.

use std::cell::Cell;

/// What a theme sets for what moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Motion {
    /// The ring that turns while something is waited for grows and shrinks.
    pub breathing_spinner: bool,
    /// A press makes a wave.
    pub rippling: bool,
}

thread_local! {
    /// GPUI draws on one thread.
    static MOTION: Cell<Motion> = const {
        Cell::new(Motion {
            breathing_spinner: false,
            rippling: false,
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
