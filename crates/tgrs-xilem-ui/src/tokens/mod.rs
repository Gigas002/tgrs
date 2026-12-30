//! Design tokens and Masonry `DefaultProperties` for `tgrs-xilem`,
//! modeled on official Telegram Desktop (Night theme).

pub mod control;
pub mod font;
pub mod palette;
pub mod properties;
pub mod spacing;
pub mod theme;
pub mod typeface;
pub mod typography;

pub use control::{Control, Controls, Style, sides};
pub use palette::Palette;
pub use properties::default_properties;
pub use spacing::Spacing;
pub use theme::{Form, Theme};
pub use typeface::{Face, Faces};
pub use typography::Typography;
