//! Colors and sizes of the design system.

mod palette;
mod size;
mod typeface;

pub use palette::NightPalette;
pub use size::Size;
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
