//! Unified resolver: CLI > config files > built-in defaults.
//!
//! Delegates shared settings resolution to `tgrs-app::settings` and adds
//! TUI-specific `keymap.toml` and `theme.toml`.

use std::{ffi::OsString, path::PathBuf};

use tgrs_app::settings::{SharedCliOverrides, SharedSettings, SharedSettingsError, load_file};
use tgrs_client::{ClientParams as TdParams, TdLogging};
#[cfg(test)]
use tgrs_client::{Proxy, ProxyKind};

#[cfg(test)]
use crate::config::{FileChooser, Rotation};
use crate::{
    config::{self, ConfigError, CredentialStore, LogLevel},
    utils::PathsError,
};

/// The key bindings, resolved from `keymap.toml` over the bundled ones.
pub mod keymap;
pub mod look;
pub mod theme;

#[cfg(test)]
mod tests;

pub use keymap::{ActionBinding, KeyMap, Keymap, KeymapError, is_plain_char};
pub use look::Look;
pub use tgrs_app::settings::{
    App, DEFAULT_API_HASH, DEFAULT_API_ID, DEFAULT_LOG_KEEP, DEFAULT_PROXY_PORT,
    DEFAULT_TDLIB_VERBOSITY, Dirs, Logging, Media, Notifications, QuietHours, resolve_editor,
};
pub use theme::{BorderSurface, HighlightGroup, Theme};

/// Values taken from the command line, already converted from `clap` types.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CliOverrides {
    /// `config.toml`; None for the one in the config directory.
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
    /// Open the TUI over offline sample chats.
    Demo,
    /// Log out of Telegram.
    Logout,
}

/// Everything tgrs runs with: the command line over `config.toml` over the defaults.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// The directories files are kept in.
    pub dirs: Dirs,
    /// Resolved default config directory (`$XDG_CONFIG_HOME/tgrs`).
    pub config_dir: PathBuf,
    /// `[app]` + `[tui]`.
    pub app: App,
    /// `[logger]`.
    pub logging: Logging,
    /// `[telegram]`: what TDLib starts with.
    pub telegram: TdParams,
    /// TDLib's own log.
    pub tdlib_log: TdLogging,
    /// The key bindings.
    pub keymap: Keymap,
    /// `theme.toml`.
    pub look: Look,
    /// The file it is from, whether or not there is one.
    pub theme_file: PathBuf,
    /// What was skipped in the files, each naming its file, to report after logging starts.
    pub warnings: Vec<String>,
    /// Where the key of the encrypted database is kept.
    pub credentials: CredentialStore,
    /// `[notifications]`.
    pub notifications: Notifications,
    /// `[media]`.
    pub media: Media,
    /// What to do.
    pub command: Command,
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

impl From<SharedSettingsError> for SettingsError {
    fn from(err: SharedSettingsError) -> Self {
        match err {
            SharedSettingsError::Paths(e) => Self::Paths(e),
            SharedSettingsError::Config(e) => Self::Config(e),
            SharedSettingsError::Absolute { path, source } => Self::Absolute { path, source },
            SharedSettingsError::RelativePath { key, path } => Self::RelativePath { key, path },
            SharedSettingsError::MissingFile { path } => Self::MissingFile { path },
            SharedSettingsError::LogKeep => Self::LogKeep,
            SharedSettingsError::QuietHours(s) => Self::QuietHours(s),
        }
    }
}

impl Settings {
    /// Resolves settings from CLI values and config files; `lookup` reads the
    /// `HOME` and XDG variables (typically `std::env::var_os`).
    pub fn resolve<F>(cli: CliOverrides, lookup: F) -> Result<Self, SettingsError>
    where
        F: Fn(&str) -> Option<OsString>,
    {
        let shared = SharedSettings::resolve(
            SharedCliOverrides {
                config: cli.config,
                theme: cli.theme.clone(),
                log_dir: cli.log_dir,
                log_level: cli.log_level,
            },
            &lookup,
        )?;

        let user_keymap = load_file(
            cli.keymap,
            &shared.config_dir,
            config::keymap::FILE_NAME,
            config::keymap::load,
        )?;
        let keymap = Keymap::resolve(&config::keymap::bundled(), user_keymap.as_ref())?;

        let (theme_file, mut warnings) = load_file(
            cli.theme,
            &shared.config_dir,
            config::theme::FILE_NAME,
            config::theme::load,
        )?
        .unwrap_or_default();
        let look = Look::resolve(&theme_file, &shared.theme, &mut warnings);
        let own = warnings.iter().map(|entry| format!("theme.toml: {entry}"));
        let warnings = shared.warnings.into_iter().chain(own).collect();

        Ok(Self {
            dirs: shared.dirs,
            config_dir: shared.config_dir,
            app: shared.app,
            logging: shared.logging,
            telegram: shared.telegram,
            tdlib_log: shared.tdlib_log,
            keymap,
            look,
            theme_file: shared.theme_file,
            warnings,
            credentials: shared.credentials,
            notifications: shared.notifications,
            media: shared.media,
            command: cli.command,
        })
    }

    /// Defaults only: no config files or CLI values.
    #[cfg(test)]
    pub(crate) fn for_tests() -> Self {
        let home = if cfg!(windows) {
            "C:/nonexistent/tgrs-test-home"
        } else {
            "/nonexistent/tgrs-test-home"
        };
        Self::resolve(CliOverrides::default(), |key| {
            (key == "HOME").then(|| home.into())
        })
        .expect("default settings resolve")
    }

    /// Defaults with the `theme.toml` `toml`, which must be right.
    #[cfg(test)]
    pub(crate) fn with_theme(toml: &str) -> Self {
        let table = toml::from_str(toml).unwrap();
        let (file, mut warnings) = config::theme::parse(&table);
        let nowhere = std::path::Path::new("");
        let (shared, skipped) = tgrs_app::theme::parse(&table, nowhere, nowhere);
        let look = Look::resolve(&file, &shared, &mut warnings);
        assert_eq!((warnings, skipped), (Vec::new(), Vec::new()));
        Self {
            look,
            ..Self::for_tests()
        }
    }
}
