//! The directories of tgrs and small path helpers.
//!
//! Everything here is pure: environment values come in through a lookup
//! function, so callers decide where they are read from.

use std::path::{Path, PathBuf};

pub use crate::platform::dirs::BaseDirs;

#[cfg(test)]
mod tests;

/// Directory name used under every base directory.
pub const APP_NAME: &str = "tgrs";

/// Why the platform's directories couldn't be found.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum PathsError {
    /// `$HOME` isn't set.
    #[error("HOME is not set or is not an absolute path")]
    NoHome,
}

/// Default tgrs directories derived from [`BaseDirs`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppDirs {
    /// `config.toml`, `keymap.toml` and `theme.toml`.
    pub config: PathBuf,
    /// TDLib database and downloaded files.
    pub data: PathBuf,
    /// Logs.
    pub state: PathBuf,
}

impl AppDirs {
    /// tgrs's directories under the `base` ones.
    pub fn new(base: &BaseDirs) -> Self {
        Self {
            config: base.config_home.join(APP_NAME),
            data: base.data_home.join(APP_NAME),
            state: base.state_home.join(APP_NAME),
        }
    }
}

/// Expands a leading `~` (alone or followed by `/`) to `home`.
///
/// `~user` forms are left untouched.
pub fn expand_tilde(path: &Path, home: &Path) -> PathBuf {
    match path.strip_prefix("~") {
        Ok(rest) => home.join(rest),
        Err(_) => path.to_path_buf(),
    }
}
