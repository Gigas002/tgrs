//! What Windows does for tgrs, with the same functions as `tgrs-linux`. On other systems the
//! crate is empty.

// Only for its feature `bundled` (see Cargo.toml)
#[cfg(all(windows, feature = "sqlite"))]
use rusqlite as _;

#[cfg(windows)]
pub mod clipboard;
#[cfg(all(windows, feature = "file-chooser"))]
pub mod dialog;
#[cfg(windows)]
pub mod dirs;
#[cfg(windows)]
pub mod files;
#[cfg(all(not(windows), test))]
mod files;
#[cfg(windows)]
pub mod motion;
#[cfg(all(windows, feature = "notifications"))]
pub mod notifications;
#[cfg(windows)]
pub mod process;
