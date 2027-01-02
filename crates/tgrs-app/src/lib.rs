//! Shared application and desktop services for `tgrs` (TUI and GUIs).

pub mod attachment;
pub mod bridge;
pub mod config;
pub mod credentials;
pub mod file_chooser;
pub mod logger;
pub mod media;
pub mod notifier;
pub mod photo;
pub mod player;
pub mod presence;
pub mod preview;
pub mod qr;
pub mod session;
pub mod settings;
pub mod sound;
pub mod theme;
pub mod utils;

// What the system does for tgrs: one crate each, with the same functions
#[cfg(not(windows))]
use tgrs_linux as platform;
#[cfg(windows)]
use tgrs_windows as platform;

pub use platform::{clipboard, motion};
