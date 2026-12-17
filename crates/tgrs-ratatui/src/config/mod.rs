//! Discovery, reading and deserialization of tgrs's TOML files:
//! `config.toml` (shared via `tgrs-app`), `keymap.toml` and `theme.toml`.

/// `keymap.toml`: key bindings.
pub mod keymap;
pub mod theme;

#[cfg(test)]
mod tests;

pub use keymap::KeymapFile;
pub use tgrs_app::config::{
    AppFile, ConfigError, CredentialStore, CredentialsFile, FILE_NAME, FileChooser, FileConfig,
    GuiFile, LogLevel, LoggerFile, MediaFile, NotificationsFile, PrivacyFile, ProxyFile, ProxyType,
    Rotation, TelegramFile, TuiFile, load, parse, read_toml,
};
pub use theme::ThemeFile;

/// Built-in defaults, relative to the config directory; used when a file is
/// missing.
pub const BUNDLED_FILES: &[(&str, &str)] = &[
    (FILE_NAME, include_str!("../../../../examples/config.toml")),
    (keymap::FILE_NAME, keymap::BUNDLED),
];
