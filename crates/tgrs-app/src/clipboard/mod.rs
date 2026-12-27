//! The clipboard: `wayland` on Linux, `windows` on Windows. Both name what is on it by its
//! MIME type.

#[cfg(not(windows))]
mod wayland;
#[cfg(windows)]
mod windows;

#[cfg(not(windows))]
use wayland as platform;
#[cfg(windows)]
use windows as platform;

pub(crate) use platform::{contents, offered};
pub use platform::{set_text, text};
