//! Colors, sizes and fonts of the design system, and egui's style made of them.

mod palette;
mod size;
mod theme;

pub use palette::NightPalette;
pub use size::Size;
pub use theme::{BOLD, FontFile, Fonts, install_fonts, install_style};

/// Fills in tokens for a test.
#[cfg(test)]
pub(crate) fn install_for_tests() {
    NightPalette::install(|_| 0x8080_80ff);
    Size::install(|_| 14.0);
}
