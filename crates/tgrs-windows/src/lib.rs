//! What Windows does for tgrs, in place of the Wayland, XDG and D-Bus services used on Linux.
//! On other systems the crate is empty.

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
#[cfg(all(windows, feature = "keychain"))]
pub mod keychain;
