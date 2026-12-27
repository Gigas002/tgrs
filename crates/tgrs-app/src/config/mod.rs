//! Discovery, reading and deserialization of `config.toml` shared by both
//! `tgrs` (TUI) and `tgrs-gui` (GUI).
//!
//! Every field is optional; precedence and defaults are applied in [`crate::settings`].

use std::{
    io,
    path::{Path, PathBuf},
};

use serde::Deserialize;

/// The config file's name, in tgrs's config directory.
pub const FILE_NAME: &str = "config.toml";

/// Raw contents of `config.toml`. Unknown keys are ignored.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct FileConfig {
    /// `[app]`: shared settings (and TUI fallbacks for pre-`[tui]` configs).
    pub app: AppFile,
    /// `[tui]`: terminal UI settings.
    pub tui: TuiFile,
    /// `[gui]`: graphical UI settings.
    pub gui: GuiFile,
    /// `[logger]`.
    pub logger: LoggerFile,
    /// `[telegram]`.
    pub telegram: TelegramFile,
    /// `[credentials]`.
    pub credentials: CredentialsFile,
    /// `[notifications]`.
    pub notifications: NotificationsFile,
    /// `[media]`.
    pub media: MediaFile,
}

/// `[app]`: shared application behavior.
///
/// TUI-specific keys (`mouse_support`, `paste_support`, `show_status_bar`,
/// `show_title_bar`, `editor`) are also accepted here as fallbacks when unset
/// in `[tui]`.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct AppFile {
    /// Mouse support in the terminal (prefer `[tui].mouse_support`).
    pub mouse_support: Option<bool>,
    /// Bracketed paste support in the terminal (prefer `[tui].paste_support`).
    pub paste_support: Option<bool>,
    /// Show the status bar at the bottom (prefer `[tui].show_status_bar`).
    pub show_status_bar: Option<bool>,
    /// Show the title bar at the top (prefer `[tui].show_title_bar`).
    pub show_title_bar: Option<bool>,
    /// Emoji for a message's status (edited, reply, sent, seen) instead of ASCII.
    pub use_emoji_icons: Option<bool>,
    /// Where downloaded media is saved.
    pub download_dir: Option<PathBuf>,
    /// How files to send are picked.
    pub file_chooser: Option<FileChooser>,
    /// The command messages are written in (prefer `[tui].editor`).
    pub editor: Option<String>,
    /// Lower baseline RAM usage across all frontends: disables TDLib's message
    /// database & auto preview downloads unless explicitly enabled, and tightens
    /// in-memory preview/animation caches.
    pub low_memory: Option<bool>,
}

/// `[tui]`: terminal UI behavior.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct TuiFile {
    /// Mouse support in the terminal.
    pub mouse_support: Option<bool>,
    /// Bracketed paste support in the terminal.
    pub paste_support: Option<bool>,
    /// Show the status bar at the bottom.
    pub show_status_bar: Option<bool>,
    /// Show the title bar at the top.
    pub show_title_bar: Option<bool>,
    /// The command messages are written in, e.g. `nvim` or `code --wait`.
    pub editor: Option<String>,
}

/// `[gui]`: graphical UI behavior (`tgrs-gui`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct GuiFile {
    /// Font family name (fontconfig / CSS family list).
    pub font_family: Option<String>,
    /// The fonts for what `font_family` has no character for.
    pub fonts_fallback: Option<Vec<String>>,
    /// Base font size in logical pixels.
    pub font_size: Option<f32>,
    /// Initial window width in logical pixels.
    pub window_width: Option<f64>,
    /// Initial window height in logical pixels.
    pub window_height: Option<f64>,
    /// Chat list sidebar width in logical pixels.
    pub sidebar_width: Option<f64>,
    /// Show circular avatars next to chats and messages.
    pub show_avatars: Option<bool>,
    /// Denser spacing for chat list and messages.
    pub compact_mode: Option<bool>,
    /// Maximum width (logical pixels) for inline photo/sticker previews.
    pub inline_media_max_width: Option<f64>,
}

/// `[logger]`: tgrs's own log.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct LoggerFile {
    /// How much the log records; `--log-level`, `-v` and `-q` override it.
    pub level: Option<LogLevel>,
    /// The log directory; `--log-dir` overrides it.
    pub dir: Option<PathBuf>,
    /// How often the log file rotates.
    pub rotation: Option<Rotation>,
    /// How many rotated log files are kept.
    pub keep: Option<usize>,
}

/// Which Telegram backend engine to use (`[telegram] backend`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TelegramBackend {
    /// TDLib (`tgrs-tdlib`), the default but on Windows, where it can't be built.
    #[cfg_attr(not(windows), default)]
    Tdlib,
    /// Native Rust MTProto engine (`tgrs-engine` on our `grammers`), the default on Windows.
    #[cfg_attr(windows, default)]
    Grammers,
}

/// `[telegram]`: backend connection parameters.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct TelegramFile {
    /// Which Telegram backend to run (`tdlib` or `grammers`).
    pub backend: Option<TelegramBackend>,
    /// The Telegram API id, from my.telegram.org.
    pub api_id: Option<i32>,
    /// The Telegram API hash, from my.telegram.org.
    pub api_hash: Option<String>,
    /// The TDLib database directory.
    pub database_dir: Option<PathBuf>,
    /// Keep information about downloaded and uploaded files between restarts.
    pub use_file_database: Option<bool>,
    /// Keep users, groups, channels and secret chats between restarts.
    pub use_chat_info_database: Option<bool>,
    /// Keep chats and messages between restarts.
    pub use_message_database: Option<bool>,
    /// Use Telegram's test servers.
    pub use_test_dc: Option<bool>,
    /// IETF language tag of the system language.
    pub system_language_code: Option<String>,
    /// The device model reported to Telegram (defaults to `<binary> (<host/hardware>)`).
    pub device_model: Option<String>,
    /// The operating system version reported to Telegram (defaults to `/etc/os-release` or OS/arch).
    pub system_version: Option<String>,
    /// TDLib's log verbosity: 0 fatal to 5 verbose.
    pub log_verbosity: Option<i32>,
    /// TDLib's log file.
    pub log_path: Option<PathBuf>,
    /// Also redirect stderr to TDLib's log.
    pub log_redirect_stderr: Option<bool>,
    /// `[telegram.proxy]`: a proxy to Telegram, ignored without `server`.
    pub proxy: Option<ProxyFile>,
}

/// `[telegram.proxy]`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ProxyFile {
    /// `type`: the proxy's protocol.
    pub r#type: Option<ProxyType>,
    /// The proxy's host.
    pub server: Option<String>,
    /// The proxy's port.
    pub port: Option<i32>,
    /// SOCKS5 or HTTP user name.
    pub username: Option<String>,
    /// SOCKS5 or HTTP password.
    pub password: Option<String>,
    /// HTTP only: the proxy handles only HTTP requests (no CONNECT).
    pub http_only: Option<bool>,
    /// MTProto only: the hex-encoded secret.
    pub secret: Option<String>,
}

/// `[credentials]`: where secrets are kept.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CredentialsFile {
    /// Where the database key is kept.
    pub store: Option<CredentialStore>,
}

/// `[notifications]`: desktop notifications for new messages.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct NotificationsFile {
    /// Desktop notifications for new messages.
    pub enabled: Option<bool>,
    /// Include the message's text.
    pub show_preview: Option<bool>,
    /// A sound from the freedesktop sound theme; empty for silence.
    pub sound: Option<String>,
    /// Daily hours without notifications, `HH:MM-HH:MM` in local time.
    pub quiet_hours: Option<String>,
    /// Clicking a notification opens its chat.
    pub open_on_click: Option<bool>,
    /// The number of unread messages in the window/terminal title.
    pub unread_in_title: Option<bool>,
}

/// `[media]`: automatic downloads and the local file cache.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct MediaFile {
    /// Load previews of photos, videos and stickers without being asked.
    pub auto_download_previews: Option<bool>,
    /// Previews bigger than this (MiB) aren't loaded automatically; 0 for no limit.
    pub max_preview_size_mb: Option<u64>,
    /// At start-up, trim the file cache to this size (MiB); 0 keeps it all.
    pub cache_max_size_mb: Option<u64>,
    /// At start-up, delete cached files unused for this many days; 0 keeps them.
    pub cache_max_age_days: Option<u64>,
}

/// Where the key of the encrypted TDLib database is kept.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CredentialStore {
    /// The system keychain when available, else an unencrypted database.
    #[default]
    Auto,
    /// Only the system keychain; fail when it is unavailable.
    Keychain,
    /// No keychain: the database is not encrypted.
    Plain,
}

/// A proxy's protocol.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProxyType {
    /// SOCKS5.
    #[default]
    Socks5,
    /// HTTP.
    Http,
    /// MTProto.
    Mtproto,
}

/// How much a log records: `off`, `error`, `warn`, `info`, `debug` or `trace`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
#[allow(missing_docs)]
pub enum LogLevel {
    Off,
    Error,
    Warn,
    #[default]
    Info,
    Debug,
    Trace,
}

/// How files to send are picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileChooser {
    /// The desktop's file dialog (XDG desktop portal), or the built-in
    /// explorer when there's none.
    #[default]
    System,
    /// The file explorer inside tgrs.
    Builtin,
}

/// How often the log file rotates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rotation {
    /// Every minute.
    Minutely,
    /// Every hour.
    Hourly,
    /// Every day.
    #[default]
    Daily,
    /// Never: one file.
    Never,
}

/// A config file that couldn't be loaded.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("failed to read {}: {source}", path.display())]
    /// It couldn't be read.
    Io {
        /// The file.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },

    /// It isn't valid TOML or has wrong values.
    #[error("invalid {}: {source}", path.display())]
    Parse {
        /// The file.
        path: PathBuf,
        /// Why.
        source: toml::de::Error,
    },
}

/// Loads a `config.toml` file; a missing file is `Ok(None)`.
pub fn load(path: &Path) -> Result<Option<FileConfig>, ConfigError> {
    read_toml(path)
}

/// Parses `config.toml` contents.
pub fn parse(content: &str) -> Result<FileConfig, toml::de::Error> {
    toml::from_str(content)
}

/// Reads and deserializes a TOML file; a missing file is `Ok(None)`.
pub fn read_toml<T: serde::de::DeserializeOwned>(path: &Path) -> Result<Option<T>, ConfigError> {
    let content = match std::fs::read_to_string(path) {
        Ok(content) => content,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(ConfigError::Io {
                path: path.to_path_buf(),
                source,
            });
        }
    };

    toml::from_str(&content)
        .map(Some)
        .map_err(|source| ConfigError::Parse {
            path: path.to_path_buf(),
            source,
        })
}
