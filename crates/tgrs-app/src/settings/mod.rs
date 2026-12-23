//! Shared settings resolver: CLI overrides > `config.toml` > built-in defaults.

use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

use tgrs_assets::Tokens;
use tgrs_tdlib::client::{Proxy, ProxyKind, TdLogging, TdParams};

use crate::{
    config::{
        self, ConfigError, CredentialStore, FileChooser, FileConfig, GuiFile, LogLevel, ProxyFile,
        ProxyType, Rotation,
    },
    utils::{self, AppDirs, PathsError, XdgDirs},
};

/// Default public Telegram API ID (TDLib's public example credentials).
///
/// Note: Telegram maps `api_id` to the application name shown in Active Sessions
/// server-side (`94575` is displayed as `tdlibexample`). To show your own app
/// name (e.g. `tgrs`), register credentials at <https://my.telegram.org> and
/// set `telegram.api_id` and `telegram.api_hash` in `config.toml`.
pub const DEFAULT_API_ID: i32 = 94575;
/// The API hash that goes with [`DEFAULT_API_ID`].
pub const DEFAULT_API_HASH: &str = "a3406de8d171bb422bb6ddf3bbd800e2";
/// Rotated log files kept unless `logger.keep` says otherwise.
pub const DEFAULT_LOG_KEEP: usize = 7;
/// TDLib's log verbosity unless `telegram.log_verbosity` says otherwise.
pub const DEFAULT_TDLIB_VERBOSITY: i32 = 2;
/// A proxy's port unless `telegram.proxy.port` says otherwise.
pub const DEFAULT_PROXY_PORT: i32 = 1080;

/// Common CLI overrides accepted by both `tgrs` and `tgrs-gui`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SharedCliOverrides {
    /// `--config` path; `None` for the default in `$XDG_CONFIG_HOME/tgrs`.
    pub config: Option<PathBuf>,
    /// `--log-dir`.
    pub log_dir: Option<PathBuf>,
    /// `--log-level`, `-v` or `-q`.
    pub log_level: Option<LogLevel>,
}

/// Shared resolved settings used by both `tgrs` and `tgrs-gui`.
#[derive(Debug, Clone, PartialEq)]
pub struct SharedSettings {
    /// The directories files are kept in.
    pub dirs: Dirs,
    /// Resolved default config directory (`$XDG_CONFIG_HOME/tgrs`).
    pub config_dir: PathBuf,
    /// `[app]` + `[tui]` resolved.
    pub app: App,
    /// `[gui]` resolved.
    pub gui: Gui,
    /// `[logger]`.
    pub logging: Logging,
    /// `[telegram]`: what TDLib starts with.
    pub telegram: TdParams,
    /// TDLib's own log.
    pub tdlib_log: TdLogging,
    /// Where the key of the encrypted TDLib database is kept.
    pub credentials: CredentialStore,
    /// `[notifications]`.
    pub notifications: Notifications,
    /// `[media]`.
    pub media: Media,
    /// `[privacy]`.
    pub privacy: Privacy,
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

/// `[app]` (and `[tui]`), resolved.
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
    /// Prefer minimal RAM footprint (tighter caches, no auto-download previews or
    /// message DB unless explicitly configured).
    pub low_memory: bool,
}

/// `[gui]`, resolved.
#[derive(Debug, Clone, PartialEq)]
pub struct Gui {
    /// Font family name.
    pub font_family: String,
    /// The fonts for what `font_family` has no character for; no others are used.
    pub fonts_fallback: Vec<String>,
    /// Base font size in logical pixels.
    pub font_size: f32,
    /// Initial window width in logical pixels.
    pub window_width: f64,
    /// Initial window height in logical pixels.
    pub window_height: f64,
    /// Chat list sidebar width in logical pixels.
    pub sidebar_width: f64,
    /// Show circular avatars.
    pub show_avatars: bool,
    /// Compact spacing mode.
    pub compact_mode: bool,
    /// Maximum width (logical pixels) for inline media previews.
    pub inline_media_max_width: f64,
}

impl Default for Gui {
    fn default() -> Self {
        Self {
            font_family: "sans-serif".to_owned(),
            fonts_fallback: ["sans-serif", "monospace", "emoji"]
                .map(str::to_owned)
                .to_vec(),
            font_size: 14.0,
            window_width: 1120.0,
            window_height: 760.0,
            sidebar_width: 300.0,
            show_avatars: true,
            compact_mode: false,
            inline_media_max_width: 420.0,
        }
    }
}

impl Gui {
    /// The design tokens in this font size and density.
    pub fn tokens(&self) -> Tokens {
        Tokens::new(self.font_size, self.compact_mode)
    }

    fn resolve(file: &GuiFile) -> Self {
        let d = Self::default();
        Self {
            font_family: file
                .font_family
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map_or(d.font_family, str::to_owned),
            fonts_fallback: file.fonts_fallback.clone().unwrap_or(d.fonts_fallback),
            font_size: file
                .font_size
                .filter(|v| v.is_finite() && *v >= 6.0)
                .unwrap_or(d.font_size),
            window_width: file
                .window_width
                .filter(|v| v.is_finite() && *v >= 320.0)
                .unwrap_or(d.window_width),
            window_height: file
                .window_height
                .filter(|v| v.is_finite() && *v >= 240.0)
                .unwrap_or(d.window_height),
            sidebar_width: file
                .sidebar_width
                .filter(|v| v.is_finite() && *v >= 160.0)
                .unwrap_or(d.sidebar_width),
            show_avatars: file.show_avatars.unwrap_or(d.show_avatars),
            compact_mode: file.compact_mode.unwrap_or(d.compact_mode),
            inline_media_max_width: file
                .inline_media_max_width
                .filter(|v| v.is_finite() && *v >= 120.0)
                .unwrap_or(d.inline_media_max_width),
        }
    }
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
    /// The window/terminal title counts unread messages in unmuted chats.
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

    fn resolve(file: &config::MediaFile) -> Self {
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

/// Shared settings resolution errors.
#[derive(Debug, thiserror::Error)]
pub enum SharedSettingsError {
    /// The platform's directories couldn't be found.
    #[error(transparent)]
    Paths(#[from] PathsError),

    /// A config file couldn't be loaded.
    #[error(transparent)]
    Config(#[from] ConfigError),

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

impl SharedSettings {
    /// Resolves shared settings from CLI values and `config.toml`.
    pub fn resolve<F>(cli: SharedCliOverrides, lookup: &F) -> Result<Self, SharedSettingsError>
    where
        F: Fn(&str) -> Option<OsString>,
    {
        let xdg = XdgDirs::from_lookup(lookup)?;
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
                0 => return Err(SharedSettingsError::LogKeep),
                keep => keep,
            },
        };

        let download_dir = from_config("app.download_dir", file.app.download_dir.clone())?
            .unwrap_or_else(|| xdg.download_dir.clone());
        let editor_cfg = file.tui.editor.as_deref().or(file.app.editor.as_deref());
        let editor = resolve_editor(editor_cfg, lookup);
        let app = resolve_app(&file, download_dir, editor);
        let gui = Gui::resolve(&file.gui);
        let telegram = resolve_telegram(&file, &dirs, app.low_memory, &from_config)?;
        let tdlib_log = TdLogging {
            verbosity_level: file
                .telegram
                .log_verbosity
                .unwrap_or(DEFAULT_TDLIB_VERBOSITY),
            path: from_config("telegram.log_path", file.telegram.log_path.clone())?
                .unwrap_or_else(|| dirs.state.join("tdlib.log")),
            redirect_stderr: file.telegram.log_redirect_stderr.unwrap_or(false),
        };
        let mut media = Media::resolve(&file.media);
        if app.low_memory && file.media.auto_download_previews.is_none() {
            media.auto_download_previews = false;
        }

        Ok(Self {
            dirs,
            config_dir: defaults.config,
            app,
            gui,
            logging,
            telegram,
            tdlib_log,
            credentials: file.credentials.store.unwrap_or_default(),
            notifications: resolve_notifications(&file.notifications)?,
            media,
            privacy: Privacy {
                appear_online: file.privacy.appear_online.unwrap_or(true),
                send_typing: file.privacy.send_typing.unwrap_or(true),
            },
        })
    }
}

fn resolve_notifications(
    file: &config::NotificationsFile,
) -> Result<Notifications, SharedSettingsError> {
    let quiet_hours = match file.quiet_hours.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(text) => Some(
            QuietHours::parse(text)
                .ok_or_else(|| SharedSettingsError::QuietHours(text.to_owned()))?,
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

/// The editor: `tui.editor`, else `app.editor`, else `$EDITOR`, else `$VISUAL`,
/// else `vi`, split into the program and its arguments.
pub fn resolve_editor<F>(configured: Option<&str>, lookup: &F) -> Vec<String>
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

fn resolve_app(file: &FileConfig, download_dir: PathBuf, editor: Vec<String>) -> App {
    let app = &file.app;
    let tui = &file.tui;
    App {
        mouse_support: tui.mouse_support.or(app.mouse_support).unwrap_or(true),
        paste_support: tui.paste_support.or(app.paste_support).unwrap_or(true),
        show_status_bar: tui.show_status_bar.or(app.show_status_bar).unwrap_or(true),
        show_title_bar: tui.show_title_bar.or(app.show_title_bar).unwrap_or(true),
        use_emoji_icons: app.use_emoji_icons.unwrap_or(false),
        download_dir,
        file_chooser: app.file_chooser.unwrap_or_default(),
        editor,
        low_memory: app.low_memory.unwrap_or(false),
    }
}

fn resolve_telegram<P>(
    file: &FileConfig,
    dirs: &Dirs,
    low_memory: bool,
    from_config: &P,
) -> Result<TdParams, SharedSettingsError>
where
    P: Fn(&'static str, Option<PathBuf>) -> Result<Option<PathBuf>, SharedSettingsError>,
{
    let tg = &file.telegram;
    Ok(TdParams {
        api_id: tg.api_id.unwrap_or(DEFAULT_API_ID),
        api_hash: tg
            .api_hash
            .clone()
            .unwrap_or_else(|| DEFAULT_API_HASH.to_owned()),
        database_dir: from_config("telegram.database_dir", tg.database_dir.clone())?
            .unwrap_or_else(|| dirs.data.join("tdlib")),
        database_encryption_key: String::new(),
        use_file_database: tg.use_file_database.unwrap_or(true),
        use_chat_info_database: tg.use_chat_info_database.unwrap_or(true),
        use_message_database: tg.use_message_database.unwrap_or(!low_memory),
        use_test_dc: tg.use_test_dc.unwrap_or(false),
        system_language_code: tg
            .system_language_code
            .clone()
            .unwrap_or_else(|| "en".to_owned()),
        device_model: tg
            .device_model
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(detect_device_model),
        system_version: tg
            .system_version
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(detect_system_version),
        application_version: env!("CARGO_PKG_VERSION").to_owned(),
        proxy: tg.proxy.as_ref().and_then(resolve_proxy),
    })
}

fn resolve_proxy(file: &ProxyFile) -> Option<Proxy> {
    let server = file.server.as_deref()?.trim();
    if server.is_empty() {
        return None;
    }
    let kind = match file.r#type.unwrap_or_default() {
        ProxyType::Socks5 => ProxyKind::Socks5 {
            username: file.username.clone().unwrap_or_default(),
            password: file.password.clone().unwrap_or_default(),
        },
        ProxyType::Http => ProxyKind::Http {
            username: file.username.clone().unwrap_or_default(),
            password: file.password.clone().unwrap_or_default(),
            http_only: file.http_only.unwrap_or(false),
        },
        ProxyType::Mtproto => ProxyKind::Mtproto {
            secret: file.secret.clone().unwrap_or_default(),
        },
    };
    Some(Proxy {
        server: server.to_owned(),
        port: file.port.unwrap_or(DEFAULT_PROXY_PORT),
        kind,
    })
}

/// Loads `cli_path` (requiring it to exist) or `default_dir/default_name` (optional).
pub fn load_file<T>(
    cli_path: Option<PathBuf>,
    default_dir: &Path,
    default_name: &str,
    loader: fn(&Path) -> Result<Option<T>, ConfigError>,
) -> Result<Option<T>, SharedSettingsError> {
    match cli_path {
        Some(path) => {
            let path = absolute(path)?;
            loader(&path)?
                .ok_or(SharedSettingsError::MissingFile { path })
                .map(Some)
        }
        None => Ok(loader(&default_dir.join(default_name))?),
    }
}

fn config_path(
    key: &'static str,
    value: Option<PathBuf>,
    home: &Path,
) -> Result<Option<PathBuf>, SharedSettingsError> {
    let Some(path) = value else {
        return Ok(None);
    };
    let expanded = utils::expand_tilde(&path, home);
    if !expanded.is_absolute() {
        return Err(SharedSettingsError::RelativePath { key, path });
    }
    Ok(Some(expanded))
}

fn absolute(path: PathBuf) -> Result<PathBuf, SharedSettingsError> {
    if path.is_absolute() {
        return Ok(path);
    }
    std::env::current_dir()
        .map(|cwd| cwd.join(&path))
        .map_err(|source| SharedSettingsError::Absolute { path, source })
}

/// Placeholder hardware strings some motherboard BIOS/UEFI tables expose.
const GENERIC_DMI_NAMES: &[&str] = &[
    "to be filled by o.e.m.",
    "system product name",
    "default string",
    "not specified",
    "unknown",
    "none",
];

fn clean_hardware_name(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if GENERIC_DMI_NAMES.iter().any(|g| lower == *g) {
        return None;
    }
    Some(trimmed.to_owned())
}

fn format_device_model(
    client_name: &str,
    hardware: Option<&str>,
    hostname: Option<&str>,
) -> String {
    let detail = hardware.and_then(clean_hardware_name).or_else(|| {
        hostname
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    });
    match detail {
        Some(d) => format!("{client_name} ({d})"),
        None => format!(
            "{client_name} ({} {})",
            std::env::consts::OS,
            std::env::consts::ARCH
        ),
    }
}

fn detect_client_name() -> String {
    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()));
    match exe.as_deref() {
        Some(name) if name.starts_with("tgrs") => name.to_owned(),
        _ => "tgrs".to_owned(),
    }
}

/// Detects a descriptive default `device_model` such as `tgrs-gpui (ThinkPad X1)`
/// or `tgrs-ratatui (my-host)` instead of a generic `"Desktop"`.
fn detect_device_model() -> String {
    let client = detect_client_name();
    let dmi = std::fs::read_to_string("/sys/devices/virtual/dmi/id/product_name").ok();
    let host = std::fs::read_to_string("/etc/hostname").ok();
    format_device_model(&client, dmi.as_deref(), host.as_deref())
}

fn parse_os_release_pretty_name(contents: &str) -> Option<String> {
    for line in contents.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("PRETTY_NAME=") {
            let unquoted = rest.trim().trim_matches('"').trim_matches('\'').trim();
            if !unquoted.is_empty() {
                return Some(unquoted.to_owned());
            }
        }
    }
    None
}

/// Detects a descriptive default `system_version` from `/etc/os-release`
/// (falling back to `<os> <arch>`).
fn detect_system_version() -> String {
    std::fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|s| parse_os_release_pretty_name(&s))
        .unwrap_or_else(|| format!("{} {}", std::env::consts::OS, std::env::consts::ARCH))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_model_prefers_real_dmi_and_skips_oem_placeholders() {
        assert_eq!(
            format_device_model("tgrs-gpui", Some("ThinkPad X1 Carbon\n"), Some("archbox")),
            "tgrs-gpui (ThinkPad X1 Carbon)"
        );
        assert_eq!(
            format_device_model(
                "tgrs-xilem",
                Some("To Be Filled By O.E.M.\n"),
                Some("workstation\n")
            ),
            "tgrs-xilem (workstation)"
        );
        assert_eq!(
            format_device_model("tgrs-ratatui", Some("System Product Name"), Some("   ")),
            format!(
                "tgrs-ratatui ({} {})",
                std::env::consts::OS,
                std::env::consts::ARCH
            )
        );
    }

    #[test]
    fn os_release_parser_reads_pretty_name() {
        let sample = "NAME=\"Arch Linux\"\nPRETTY_NAME=\"Arch Linux\"\nID=arch\n";
        assert_eq!(
            parse_os_release_pretty_name(sample),
            Some("Arch Linux".to_owned())
        );
        assert_eq!(parse_os_release_pretty_name("ID=linux\n"), None);
    }

    #[test]
    fn tui_and_gui_sections_resolve_with_app_fallback() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("config.toml");
        std::fs::write(
            &cfg,
            r#"
[app]
mouse_support = false
editor = "nano"

[tui]
mouse_support = true
show_title_bar = false
editor = "hx"

[gui]
font_family = "Noto Sans"
font_size = 15.5
window_width = 1280
window_height = 800
sidebar_width = 320
show_avatars = false
compact_mode = true
inline_media_max_width = 500
"#,
        )
        .unwrap();

        let home = tmp.path().to_path_buf();
        let shared = SharedSettings::resolve(
            SharedCliOverrides {
                config: Some(cfg),
                ..Default::default()
            },
            &|k| (k == "HOME").then(|| home.as_os_str().to_owned()),
        )
        .unwrap();

        // [tui] takes precedence over [app]
        assert!(shared.app.mouse_support);
        assert!(!shared.app.show_title_bar);
        assert_eq!(shared.app.editor, vec!["hx"]);

        // [gui] resolves all fields
        assert_eq!(shared.gui.font_family, "Noto Sans");
        assert!((shared.gui.font_size - 15.5).abs() < f32::EPSILON);
        assert!((shared.gui.window_width - 1280.0).abs() < f64::EPSILON);
        assert!((shared.gui.window_height - 800.0).abs() < f64::EPSILON);
        assert!((shared.gui.sidebar_width - 320.0).abs() < f64::EPSILON);
        assert!(!shared.gui.show_avatars);
        assert!(shared.gui.compact_mode);
        assert!((shared.gui.inline_media_max_width - 500.0).abs() < f64::EPSILON);
    }

    #[test]
    fn low_memory_disables_message_db_and_auto_previews_unless_overridden() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("config.toml");
        std::fs::write(&cfg, "[app]\nlow_memory = true\n").unwrap();
        let home = tmp.path().to_path_buf();
        let shared = SharedSettings::resolve(
            SharedCliOverrides {
                config: Some(cfg.clone()),
                ..Default::default()
            },
            &|k| (k == "HOME").then(|| home.as_os_str().to_owned()),
        )
        .unwrap();
        assert!(shared.app.low_memory);
        assert!(!shared.telegram.use_message_database);
        assert!(!shared.media.auto_download_previews);

        // Explicit opt-in overrides still win even with low_memory = true.
        std::fs::write(
            &cfg,
            "[app]\nlow_memory = true\n[telegram]\nuse_message_database = true\n[media]\nauto_download_previews = true\n",
        )
        .unwrap();
        let overridden = SharedSettings::resolve(
            SharedCliOverrides {
                config: Some(cfg),
                ..Default::default()
            },
            &|k| (k == "HOME").then(|| home.as_os_str().to_owned()),
        )
        .unwrap();
        assert!(overridden.app.low_memory);
        assert!(overridden.telegram.use_message_database);
        assert!(overridden.media.auto_download_previews);
    }
}
