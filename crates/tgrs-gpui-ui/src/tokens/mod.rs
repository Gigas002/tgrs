//! Colors, sizes, fonts, control styles and form fields of the design system, and gpui-component's theme made of them.

mod control;
mod form;
mod motion;
mod palette;
mod size;
mod theme;
mod typeface;

pub use control::{Control, Outlined, Style};
pub use form::Form;
pub use motion::Motion;
pub use palette::{NightPalette, clear, faded};
pub use size::Size;
pub use theme::{install_fallback, install_theme, text_font, text_line};
pub use typeface::{Face, Lettered, Typeface};
