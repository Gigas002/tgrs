//! The gaps, from the shared design tokens.

use std::cell::Cell;

use gpui::{Pixels, px};

thread_local! {
    /// GPUI draws on one thread.
    static SPACE: Cell<Option<[f32; 3]>> = const { Cell::new(None) };
}

/// The gaps by what they are for; smaller in the compact mode.
pub struct Space;

impl Space {
    /// Takes every gap from `size`, which knows them by token name. Has to run before
    /// anything is drawn, on the same thread; what is drawn after another call has its gaps.
    pub fn install(size: impl Fn(&str) -> f32) {
        SPACE.set(Some([size("space.xs"), size("space.sm"), size("space.md")]));
    }

    /// Inside a control.
    pub fn xs() -> Pixels {
        gap(0)
    }

    /// Between related items.
    pub fn sm() -> Pixels {
        gap(1)
    }

    /// Padding of a panel.
    pub fn md() -> Pixels {
        gap(2)
    }
}

fn gap(step: usize) -> Pixels {
    px(SPACE
        .get()
        .expect("Space::install runs before anything is drawn")[step])
}
