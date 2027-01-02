//! What Linux does for tgrs, through Wayland, XDG and D-Bus services. `tgrs-windows` has the
//! same functions for Windows, where this crate is empty.

#[cfg(not(windows))]
pub mod clipboard;
#[cfg(all(not(windows), feature = "file-chooser"))]
pub mod dialog;
#[cfg(not(windows))]
pub mod dirs;
#[cfg(not(windows))]
pub mod files;
#[cfg(not(windows))]
pub mod motion;
#[cfg(all(not(windows), feature = "notifications"))]
pub mod notifications;
#[cfg(not(windows))]
pub mod process;
