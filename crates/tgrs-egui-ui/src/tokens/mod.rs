//! Colors, sizes and fonts of the design system, and egui's style made of them.

mod control;
mod palette;
mod size;
mod theme;
mod typeface;

pub use control::{Control, Style};
pub use palette::{NightPalette, rgba};
pub use size::Size;
pub use theme::{BOLD, FontFile, Fonts, OwnFont, install_fonts, install_style};
pub use typeface::{Font, Typeface, bold};

/// Fills in tokens for a test.
#[cfg(test)]
pub(crate) fn install_for_tests() {
    NightPalette::install(|_| 0x8080_80ff);
    Size::install(|_| 14.0);
    Typeface::install(|_| Font {
        family: None,
        size: 14.0,
        bold: false,
    });
}
