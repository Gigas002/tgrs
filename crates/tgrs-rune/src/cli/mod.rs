//! Command-line arguments for `tgrs-rune`.

use std::path::PathBuf;

use clap::{ArgAction, Parser, Subcommand};
use tgrs_app::{config::LogLevel, settings::SharedCliOverrides};

/// Log level CLI argument wrapper (`tgrs_app::config::LogLevel` stays free of `clap`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
#[allow(missing_docs)]
pub enum CliLogLevel {
    Off,
    Error,
    Warn,
    Info,
    Debug,
    Trace,
}

impl From<CliLogLevel> for LogLevel {
    fn from(value: CliLogLevel) -> Self {
        match value {
            CliLogLevel::Off => Self::Off,
            CliLogLevel::Error => Self::Error,
            CliLogLevel::Warn => Self::Warn,
            CliLogLevel::Info => Self::Info,
            CliLogLevel::Debug => Self::Debug,
            CliLogLevel::Trace => Self::Trace,
        }
    }
}

/// Rune-based graphical UI for Telegram.
#[derive(Debug, Parser)]
#[command(name = "tgrs-rune", version, about)]
pub struct Cli {
    /// Config file [default: $XDG_CONFIG_HOME/tgrs/config.toml, on Windows %APPDATA%\tgrs\config.toml].
    #[arg(long, global = true, value_name = "FILE")]
    pub config: Option<PathBuf>,

    /// Theme file [default: $XDG_CONFIG_HOME/tgrs/theme.toml].
    #[arg(long, global = true, value_name = "FILE")]
    pub theme: Option<PathBuf>,

    /// Directory for logs [default: $XDG_STATE_HOME/tgrs/logs, on Windows %LOCALAPPDATA%\tgrs\logs].
    #[arg(long, global = true, value_name = "DIR")]
    pub log_dir: Option<PathBuf>,

    /// Log level for tgrs-rune's own log.
    #[arg(long, global = true, value_enum, conflicts_with_all = ["verbose", "quiet"])]
    pub log_level: Option<CliLogLevel>,

    /// Log more: -v debug, -vv trace.
    #[arg(short, long, global = true, action = ArgAction::Count, conflicts_with = "quiet")]
    pub verbose: u8,

    /// Log errors only.
    #[arg(short, long, global = true)]
    pub quiet: bool,

    /// Run with offline sample chats and messages (no TDLib connection).
    #[arg(long)]
    pub demo: bool,

    #[command(subcommand)]
    #[allow(missing_docs)]
    pub command: Option<Command>,
}

/// Subcommands supported by `tgrs-rune`.
#[derive(Debug, Subcommand, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Command {
    /// Log out of Telegram.
    Logout,
}

impl Cli {
    /// Converts parsed CLI flags into shared settings overrides.
    pub fn overrides(&self) -> SharedCliOverrides {
        let log_level = match (self.log_level, self.verbose, self.quiet) {
            (Some(level), ..) => Some(level.into()),
            (None, _, true) => Some(LogLevel::Error),
            (None, 0, false) => None,
            (None, 1, false) => Some(LogLevel::Debug),
            (None, _, false) => Some(LogLevel::Trace),
        };
        SharedCliOverrides {
            config: self.config.clone(),
            theme: self.theme.clone(),
            log_dir: self.log_dir.clone(),
            log_level,
        }
    }
}
