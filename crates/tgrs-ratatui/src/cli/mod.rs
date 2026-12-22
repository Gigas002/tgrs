//! Command-line definitions. Parsed only in `main`, then converted into
//! [`CliOverrides`] so no `clap` type crosses the settings boundary.

use std::path::PathBuf;

use clap::{ArgAction, Parser, Subcommand};

use crate::{
    config::LogLevel,
    settings::{CliOverrides, Command as SettingsCommand},
};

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

#[cfg(test)]
mod tests;

/// A simple TUI for Telegram.
#[derive(Debug, Parser)]
#[command(name = "tgrs", version, about)]
pub struct Cli {
    /// Config file [default: $XDG_CONFIG_HOME/tgrs/config.toml].
    #[arg(long, global = true, value_name = "FILE")]
    pub config: Option<PathBuf>,

    /// Keymap file [default: $XDG_CONFIG_HOME/tgrs/keymap.toml].
    #[arg(long, global = true, value_name = "FILE")]
    pub keymap: Option<PathBuf>,

    /// Theme file [default: $XDG_CONFIG_HOME/tgrs/theme.toml].
    #[arg(long, global = true, value_name = "FILE")]
    pub theme: Option<PathBuf>,

    /// Directory for logs [default: $XDG_STATE_HOME/tgrs/logs].
    #[arg(long, global = true, value_name = "DIR")]
    pub log_dir: Option<PathBuf>,

    /// Log level for tgrs's own log.
    #[arg(long, global = true, value_enum, conflicts_with_all = ["verbose", "quiet"])]
    pub log_level: Option<CliLogLevel>,

    /// Log more: -v debug, -vv trace.
    #[arg(short, long, global = true, action = ArgAction::Count, conflicts_with = "quiet")]
    pub verbose: u8,

    /// Log errors only.
    #[arg(short, long, global = true)]
    pub quiet: bool,

    /// Run with offline sample chats and messages (no Telegram account).
    #[arg(long)]
    pub demo: bool,

    #[command(subcommand)]
    #[allow(missing_docs)] // clap would print a doc comment in `--help`
    pub command: Option<Command>,
}

#[derive(Debug, Subcommand)]
#[allow(missing_docs)] // clap would print a doc comment in `--help`
pub enum Command {
    /// Log out of Telegram.
    Logout,
}

impl Cli {
    fn log_level(&self) -> Option<LogLevel> {
        match (self.log_level, self.verbose, self.quiet) {
            (Some(level), ..) => Some(level.into()),
            (None, _, true) => Some(LogLevel::Error),
            (None, 0, false) => None,
            (None, 1, false) => Some(LogLevel::Debug),
            (None, _, false) => Some(LogLevel::Trace),
        }
    }
}

impl From<Cli> for CliOverrides {
    fn from(cli: Cli) -> Self {
        let log_level = cli.log_level();
        Self {
            config: cli.config,
            keymap: cli.keymap,
            theme: cli.theme,
            log_dir: cli.log_dir,
            log_level,
            command: match cli.command {
                Some(command) => command.into(),
                None if cli.demo => SettingsCommand::Demo,
                None => SettingsCommand::Tui,
            },
        }
    }
}

impl From<Command> for SettingsCommand {
    fn from(command: Command) -> Self {
        match command {
            Command::Logout => Self::Logout,
        }
    }
}
