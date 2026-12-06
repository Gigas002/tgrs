//! Unified resolver: CLI > config files > built-in defaults.
//!
//! [`Settings`] is the only configuration type passed below `main`.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

use libtgrs::client::{Proxy, ProxyKind, TdLogging, TdParams};

use crate::{
    config::{
        self, ConfigError, CredentialStore, FileChooser, FileConfig, LogLevel, ProxyFile,
        ProxyType, Rotation,
    },
    utils::{self, AppDirs, PathsError, XdgDirs},
};

/// The key bindings, resolved from `keymap.toml` over the bundled ones.
pub mod keymap;
pub mod theme;

#[cfg(test)]
mod tests;

pub use keymap::{ActionBinding, KeyMap, Keymap, KeymapError, is_plain_char};
pub use theme::{BorderSurface, HighlightGroup, Theme};

/// tgrs's public Telegram API credentials, from <https://my.telegram.org>.
pub const DEFAULT_API_ID: i32 = 94575;
/// The API hash that goes with [`DEFAULT_API_ID`].
pub const DEFAULT_API_HASH: &str = "a3406de8d171bb422bb6ddf3bbd800e2";
/// Rotated log files kept unless `logger.keep` says otherwise.
pub const DEFAULT_LOG_KEEP: usize = 7;
/// TDLib's log verbosity unless `telegram.log_verbosity` says otherwise.
pub const DEFAULT_TDLIB_VERBOSITY: i32 = 2;
/// A proxy's port unless `telegram.proxy.port` says otherwise.
pub const DEFAULT_PROXY_PORT: i32 = 1080;

/// Values taken from the command line, already converted from `clap` types.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CliOverrides {
    /// `config.toml`, `keymap.toml` and `theme.toml`; None for the ones in
    /// the config directory.
    pub config: Option<PathBuf>,
    /// `--keymap`.
    pub keymap: Option<PathBuf>,
    /// `--theme`.
    pub theme: Option<PathBuf>,
    /// `--log-dir`.
    pub log_dir: Option<PathBuf>,
    /// `--log-level`, `-v` or `-q`.
    pub log_level: Option<LogLevel>,
    /// The subcommand.
    pub command: Command,
}

/// What this invocation should do.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Command {
    /// Open the TUI.
    #[default]
    Tui,
    /// Log out of Telegram.
    Logout,
}

/// Everything tgrs runs with: the command line over `config.toml` over the defaults.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// The directories files are kept in.
    pub dirs: Dirs,
    /// `[app]`.
    pub app: App,
    /// `[logger]`.
    pub logging: Logging,
    /// `[telegram]`: what TDLib starts with.
    pub telegram: TdParams,
    /// TDLib's own log.
    pub tdlib_log: TdLogging,
    /// The key bindings.
    pub keymap: Keymap,
    /// The theme.
    pub theme: Theme,
    /// Problems in `theme.toml` that were skipped, to report after logging starts.
    pub warnings: Vec<String>,
    /// Where the key of the encrypted TDLib database is kept.
    pub credentials: CredentialStore,
    /// `[notifications]`.
    pub notifications: Notifications,
    /// `[media]`.
    pub media: Media,
    /// `[privacy]`.
    pub privacy: Privacy,
    /// What to do.
    pub command: Command,
}

/// The platform's directories, from the environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dirs {
    /// The home directory, for `~` in paths.
    pub home: PathBuf,
    /// `$XDG_DATA_HOME`: the TDLib database's parent.
    pub data: PathBuf,
    /// `$XDG_STATE_HOME`: the logs' parent.
    pub state: PathBuf,
}

/// `[app]`, resolved.
#[derive(Debug, Clone, PartialEq)]
pub struct App {
    /// Mouse support in the terminal.
    pub mouse_support: bool,
    /// Bracketed paste support in the terminal.
    pub paste_support: bool,
    /// Show the status bar.
    pub show_status_bar: bool,
    /// Show the title bar.
    pub show_title_bar: bool,
    /// Emoji for a message's status instead of ASCII.
    pub use_emoji_icons: bool,
    /// Where downloaded media is saved.
    pub download_dir: PathBuf,
    /// How files to send are picked.
    pub file_chooser: FileChooser,
    /// The editor messages are written in: the program and its arguments.
    pub editor: Vec<String>,
}

/// `[notifications]`, resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notifications {
    /// Desktop notifications for new messages.
    pub enabled: bool,
    /// Include the message text.
    pub show_preview: bool,
    /// The freedesktop sound name played with them; None for silence.
    pub sound: Option<String>,
    /// When no desktop notifications are shown.
    pub quiet_hours: Option<QuietHours>,
    /// Clicking a notification opens its chat.
    pub open_on_click: bool,
    /// The terminal's title counts unread messages in unmuted chats.
    pub unread_in_title: bool,
}

/// A daily span of local time without notifications, e.g. `22:00-07:30`;
/// it may pass midnight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuietHours {
    /// Minutes after midnight, the first one included.
    pub start: u16,
    /// Minutes after midnight, the first one excluded.
    pub end: u16,
}

impl QuietHours {
    /// Parses `HH:MM-HH:MM`; None when malformed or empty.
    pub fn parse(text: &str) -> Option<Self> {
        let minutes = |time: &str| {
            let (hours, minutes) = time.trim().split_once(':')?;
            let hours: u16 = hours.parse().ok()?;
            let minutes: u16 = minutes.parse().ok()?;
            (hours < 24 && minutes < 60 && time.trim().len() == 5).then_some(hours * 60 + minutes)
        };
        let (start, end) = text.split_once('-')?;
        let hours = QuietHours {
            start: minutes(start)?,
            end: minutes(end)?,
        };
        (hours.start != hours.end).then_some(hours)
    }

    /// Whether `minute` (after midnight) is quiet.
    pub fn contains(&self, minute: u16) -> bool {
        if self.start < self.end {
            (self.start..self.end).contains(&minute)
        } else {
            minute >= self.start || minute < self.end
        }
    }
}

/// `[privacy]`, resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Privacy {
    /// Show you online while tgrs runs; else others see your last seen time.
    pub appear_online: bool,
    /// Tell chats when you're typing a message.
    pub send_typing: bool,
}

/// `[media]`, resolved.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Media {
    /// Load the images shown under messages in the chat without being asked.
    pub auto_download_previews: bool,
    /// Bytes above which a preview isn't loaded automatically; 0 for no limit.
    pub max_preview_size: i64,
    /// Bytes the file cache is trimmed to at startup; 0 to keep it all.
    pub cache_max_size: i64,
    /// Seconds after which unused cached files are deleted at startup; 0 to keep them.
    pub cache_max_age: i32,
}

impl Media {
    /// Whether a preview of `size` bytes, not downloaded yet, may be loaded
    /// without being asked.
    pub fn auto_downloads(&self, size: i64) -> bool {
        self.auto_download_previews && (self.max_preview_size == 0 || size <= self.max_preview_size)
    }

    /// Whether the cache is trimmed at startup.
    pub fn trims_cache(&self) -> bool {
        self.cache_max_size > 0 || self.cache_max_age > 0
    }

    fn resolve(file: &crate::config::MediaFile) -> Self {
        const MB: u64 = 1024 * 1024;
        let bytes =
            |mb: Option<u64>| i64::try_from(mb.unwrap_or(0).saturating_mul(MB)).unwrap_or(i64::MAX);
        Media {
            auto_download_previews: file.auto_download_previews.unwrap_or(true),
            max_preview_size: bytes(file.max_preview_size_mb),
            cache_max_size: bytes(file.cache_max_size_mb),
            cache_max_age: i32::try_from(
                file.cache_max_age_days.unwrap_or(0).saturating_mul(86_400),
            )
            .unwrap_or(i32::MAX),
        }
    }
}

/// `[logger]`, resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Logging {
    /// How much the log records.
    pub level: LogLevel,
    /// The log directory.
    pub dir: PathBuf,
    /// How often the log file rotates.
    pub rotation: Rotation,
    /// Rotated log files to keep.
    pub keep: usize,
}

/// Settings that couldn't be resolved.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    /// The platform's directories couldn't be found.
    #[error(transparent)]
    Paths(#[from] PathsError),

    /// A config file couldn't be loaded.
    #[error(transparent)]
    Config(#[from] ConfigError),

    /// `keymap.toml` names an unknown key or command.
    #[error(transparent)]
    Keymap(#[from] KeymapError),

    /// A path couldn't be made absolute.
    #[error("failed to resolve {}: {source}", path.display())]
    Absolute {
        /// The path.
        path: PathBuf,
        /// Why.
        source: std::io::Error,
    },

    #[error("config.toml: `{key}` must be an absolute path (or start with `~`), got {}", path.display())]
    /// A config path is relative.
    RelativePath {
        /// The config key.
        key: &'static str,
        /// The path.
        path: PathBuf,
    },

    #[error("{} does not exist", path.display())]
    /// A file given on the command line doesn't exist.
    MissingFile {
        /// The file.
        path: PathBuf,
    },

    /// `logger.keep` is 0.
    #[error("config.toml: `logger.keep` must be at least 1")]
    LogKeep,

    /// `notifications.quiet_hours` isn't `HH:MM-HH:MM`.
    #[error("config.toml: `notifications.quiet_hours` must look like \"22:00-07:30\", got {0:?}")]
    QuietHours(String),
}

impl Settings {
    /// Resolves settings from CLI values and config files; `lookup` reads the
    /// `HOME` and XDG variables (typically `std::env::var_os`).
    pub fn resolve<F>(cli: CliOverrides, lookup: F) -> Result<Self, SettingsError>
    where
        F: Fn(&str) -> Option<OsString>,
    {
        let xdg = XdgDirs::from_lookup(&lookup)?;
        let defaults = AppDirs::new(&xdg);

        let file = load_file(
            cli.config,
            &defaults.config,
            config::FILE_NAME,
            config::load,
        )?
        .unwrap_or_default();
        let from_config = |key, path| config_path(key, path, &xdg.home);

        let dirs = Dirs {
            home: xdg.home.clone(),
            data: defaults.data,
            state: defaults.state,
        };

        let logging = Logging {
            level: cli.log_level.or(file.logger.level).unwrap_or_default(),
            dir: match cli.log_dir {
                Some(dir) => absolute(dir)?,
                None => from_config("logger.dir", file.logger.dir.clone())?
                    .unwrap_or_else(|| dirs.state.join("logs")),
            },
            rotation: file.logger.rotation.unwrap_or_default(),
            keep: match file.logger.keep.unwrap_or(DEFAULT_LOG_KEEP) {
                0 => return Err(SettingsError::LogKeep),
                keep => keep,
            },
        };

        let download_dir = from_config("app.download_dir", file.app.download_dir.clone())?
            .unwrap_or_else(|| xdg.download_dir.clone());
        let editor = resolve_editor(file.app.editor.as_deref(), &lookup);
        let app = resolve_app(&file, download_dir, editor)?;
        let telegram = resolve_telegram(&file, &dirs, &from_config)?;
        let tdlib_log = TdLogging {
            verbosity_level: file
                .telegram
                .log_verbosity
                .unwrap_or(DEFAULT_TDLIB_VERBOSITY),
            path: from_config("telegram.log_path", file.telegram.log_path.clone())?
                .unwrap_or_else(|| dirs.state.join("tdlib.log")),
            redirect_stderr: file.telegram.log_redirect_stderr.unwrap_or(false),
        };

        let user_keymap = load_file(
            cli.keymap,
            &defaults.config,
            config::keymap::FILE_NAME,
            config::keymap::load,
        )?;
        let keymap = Keymap::resolve(&config::keymap::bundled(), user_keymap.as_ref())?;

        let (theme_file, mut warnings) = load_file(
            cli.theme,
            &defaults.config,
            config::theme::FILE_NAME,
            config::theme::load,
        )?
        .unwrap_or_default();
        let theme = theme::resolve(&theme_file, &mut warnings);

        Ok(Self {
            dirs,
            app,
            logging,
            telegram,
            tdlib_log,
            keymap,
            theme,
            warnings,
            credentials: file.credentials.store.unwrap_or_default(),
            notifications: resolve_notifications(&file.notifications)?,
            media: Media::resolve(&file.media),
            privacy: Privacy {
                appear_online: file.privacy.appear_online.unwrap_or(true),
                send_typing: file.privacy.send_typing.unwrap_or(true),
            },
            command: cli.command,
        })
    }

    /// Defaults only: no config files or CLI values.
    #[cfg(test)]
    pub(crate) fn for_tests() -> Self {
        Self::resolve(CliOverrides::default(), |key| {
            (key == "HOME").then(|| "/nonexistent/tgrs-test-home".into())
        })
        .expect("default settings resolve")
    }
}

fn resolve_notifications(
    file: &crate::config::NotificationsFile,
) -> Result<Notifications, SettingsError> {
    let quiet_hours = match file.quiet_hours.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(text) => Some(
            QuietHours::parse(text).ok_or_else(|| SettingsError::QuietHours(text.to_owned()))?,
        ),
    };
    Ok(Notifications {
        enabled: file.enabled.unwrap_or(true),
        show_preview: file.show_preview.unwrap_or(true),
        sound: file.sound.clone().filter(|sound| !sound.trim().is_empty()),
        quiet_hours,
        open_on_click: file.open_on_click.unwrap_or(true),
        unread_in_title: file.unread_in_title.unwrap_or(false),
    })
}

/// The editor: `app.editor`, else `$EDITOR`, else `$VISUAL`, else `vi`,
/// split into the program and its arguments. `$EDITOR` comes first: it's
/// usually a terminal editor, where `$VISUAL` may be a graphical one.
pub(crate) fn resolve_editor<F>(configured: Option<&str>, lookup: &F) -> Vec<String>
where
    F: Fn(&str) -> Option<OsString>,
{
    let from_env = |var| lookup(var).and_then(|value| value.into_string().ok());
    configured
        .map(str::to_owned)
        .into_iter()
        .chain(from_env("EDITOR"))
        .chain(from_env("VISUAL"))
        .map(|command| {
            command
                .split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .find(|command| !command.is_empty())
        .unwrap_or_else(|| vec!["vi".to_owned()])
}

fn resolve_app(
    file: &FileConfig,
    download_dir: PathBuf,
    editor: Vec<String>,
) -> Result<App, SettingsError> {
    let app = &file.app;
    Ok(App {
        mouse_support: app.mouse_support.unwrap_or(true),
        paste_support: app.paste_support.unwrap_or(true),
        show_status_bar: app.show_status_bar.unwrap_or(true),
        show_title_bar: app.show_title_bar.unwrap_or(true),
        use_emoji_icons: app.use_emoji_icons.unwrap_or(false),
        download_dir,
        file_chooser: app.file_chooser.unwrap_or_default(),
        editor,
    })
}

fn resolve_telegram<P>(
    file: &FileConfig,
    dirs: &Dirs,
    from_config: &P,
) -> Result<TdParams, SettingsError>
where
    P: Fn(&'static str, Option<PathBuf>) -> Result<Option<PathBuf>, SettingsError>,
{
    let tg = &file.telegram;
    let api_id = tg.api_id.unwrap_or(DEFAULT_API_ID);
    let api_hash = tg
        .api_hash
        .clone()
        .unwrap_or_else(|| DEFAULT_API_HASH.to_owned());

    let use_message_database = tg.use_message_database.unwrap_or(true);

    Ok(TdParams {
        api_id,
        api_hash,
        database_dir: from_config("telegram.database_dir", tg.database_dir.clone())?
            .unwrap_or_else(|| dirs.data.join("tdlib")),
        // Read from the keychain at startup, not from config files
        database_encryption_key: String::new(),
        use_file_database: tg.use_file_database.unwrap_or(true),
        use_chat_info_database: tg.use_chat_info_database.unwrap_or(true),
        use_message_database,
        use_test_dc: tg.use_test_dc.unwrap_or(false),
        system_language_code: tg
            .system_language_code
            .clone()
            .unwrap_or_else(|| "en".into()),
        device_model: tg.device_model.clone().unwrap_or_else(|| "Desktop".into()),
        application_version: env!("CARGO_PKG_VERSION").to_owned(),
        proxy: tg.proxy.as_ref().and_then(resolve_proxy),
    })
}

/// A proxy section without a server is ignored.
fn resolve_proxy(proxy: &ProxyFile) -> Option<Proxy> {
    let server = proxy.server.clone().filter(|server| !server.is_empty())?;
    let username = proxy.username.clone().unwrap_or_default();
    let password = proxy.password.clone().unwrap_or_default();
    let kind = match proxy.r#type.unwrap_or_default() {
        ProxyType::Socks5 => ProxyKind::Socks5 { username, password },
        ProxyType::Http => ProxyKind::Http {
            username,
            password,
            http_only: proxy.http_only.unwrap_or(false),
        },
        ProxyType::Mtproto => ProxyKind::Mtproto {
            secret: proxy.secret.clone().unwrap_or_default(),
        },
    };
    Some(Proxy {
        server,
        port: proxy.port.unwrap_or(DEFAULT_PROXY_PORT),
        kind,
    })
}

/// Loads a config file given on the command line, which must exist, or
/// `name` in `config_dir`, which may be missing.
fn load_file<T>(
    cli: Option<PathBuf>,
    config_dir: &Path,
    name: &str,
    load: impl Fn(&Path) -> Result<Option<T>, ConfigError>,
) -> Result<Option<T>, SettingsError> {
    match cli {
        Some(path) => {
            let path = absolute(path)?;
            match load(&path)? {
                Some(value) => Ok(Some(value)),
                None => Err(SettingsError::MissingFile { path }),
            }
        }
        None => Ok(load(&config_dir.join(name))?),
    }
}

/// CLI paths are relative to the working directory.
fn absolute(path: PathBuf) -> Result<PathBuf, SettingsError> {
    std::path::absolute(&path).map_err(|source| SettingsError::Absolute { path, source })
}

/// Config paths expand `~` and must then be absolute; empty means unset.
fn config_path(
    key: &'static str,
    path: Option<PathBuf>,
    home: &Path,
) -> Result<Option<PathBuf>, SettingsError> {
    let Some(path) = path.filter(|path| !path.as_os_str().is_empty()) else {
        return Ok(None);
    };

    let expanded = utils::expand_tilde(&path, home);
    if expanded.is_absolute() {
        Ok(Some(expanded))
    } else {
        Err(SettingsError::RelativePath { key, path })
    }
}
