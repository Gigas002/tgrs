//! Shared application and desktop services for `tgrs` (TUI and GUIs).

pub mod assets;
pub mod attachment;
pub mod bridge;
pub mod config;
pub mod credentials;
pub mod file_chooser;
#[cfg(feature = "fonts")]
pub mod fonts;
pub mod logger;
pub mod media;
pub mod notifier;
pub mod photo;
pub mod session;
pub mod settings;
pub mod utils;
