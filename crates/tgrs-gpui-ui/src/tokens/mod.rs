//! Colors and gaps of the design system, and gpui-component's theme made of them.

mod palette;
mod space;
mod theme;

pub use palette::NightPalette;
pub use space::Space;
pub use theme::{install_fallback, install_theme, text_font};
