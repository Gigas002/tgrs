//! Colors and sizes of the design system.

mod control;
mod form;
mod motion;
mod palette;
mod size;
mod typeface;

pub use control::{Control, Style};
pub use form::Form;
pub use motion::Motion;
pub use palette::{NightPalette, rgba};
pub use size::Size;
pub use typeface::{Font, Typeface, bold};

/// Fills in tokens for a test.
#[cfg(test)]
pub(crate) fn install_for_tests() {
    NightPalette::install(|_| 0x8080_80ff);
    NightPalette::install_peers(|_| 0x8080_80ff, &[1]);
    Size::install(|_| 14.0);
    Typeface::install(|_| Font {
        family: None,
        size: 14.0,
        bold: false,
    });
}
