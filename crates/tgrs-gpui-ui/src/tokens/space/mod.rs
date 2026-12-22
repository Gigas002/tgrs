//! The gaps, from the shared design tokens.

use std::sync::OnceLock;

use gpui::{Pixels, px};

static SPACE: OnceLock<[f32; 3]> = OnceLock::new();

/// The gaps by what they are for; smaller in the compact mode.
pub struct Space;

impl Space {
    /// Takes every gap from `size`, which knows them by token name. Has to run before
    /// anything is drawn; only the first call counts.
    pub fn install(size: impl Fn(&str) -> f32) {
        SPACE.get_or_init(|| [size("space.xs"), size("space.sm"), size("space.md")]);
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
