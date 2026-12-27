//! Shared application and desktop services for `tgrs` (TUI and GUIs).

pub mod attachment;
pub mod bridge;
#[cfg(not(windows))]
pub mod clipboard;
pub mod config;
pub mod credentials;
pub mod file_chooser;
pub mod logger;
pub mod media;
pub mod notifier;
pub mod photo;
pub mod session;
pub mod settings;
pub mod utils;

#[cfg(windows)]
pub use tgrs_windows::clipboard;
