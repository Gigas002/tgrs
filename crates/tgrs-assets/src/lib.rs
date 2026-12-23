//! What every frontend draws with, built in from `assets/`: the icons and the design
//! tokens; and the system's fonts. A design system maps them to its toolkit; nothing here
//! knows one.

#[cfg(feature = "fonts")]
pub mod fonts;
mod icons;
mod tokens;

pub use icons::Icon;
pub use tokens::Tokens;
