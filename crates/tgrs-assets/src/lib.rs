//! What every frontend draws with, built in from `assets/`: the icons and the design
//! tokens, the themes others are based on; and the system's fonts. A design system maps them to its toolkit; nothing here
//! knows one.

#[cfg(feature = "fonts")]
pub mod fonts;
mod icons;
mod tokens;

pub use icons::Icon;
pub use tokens::Tokens;

/// The themes that others can be based on: the name and the `theme.toml` of each.
pub const THEMES: [(&str, &str); 1] =
    [("tdesktop", include_str!("../assets/themes/tdesktop.toml"))];
