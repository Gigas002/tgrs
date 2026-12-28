//! `tracing` subscriber setup: delegates to `tgrs-app::logger`.

use tracing::Subscriber;
use tracing_appender::non_blocking::WorkerGuard;

use crate::settings::{Command, Settings};

#[cfg(test)]
mod tests;

pub use tgrs_app::logger::{FILE_PREFIX, FILE_SUFFIX, LoggerError, level_filter, stderr_filter};

/// Whether warnings and errors are printed besides being in the log's file: not while the
/// TUI has the terminal, they would be written over it.
fn logs_to_terminal(command: &Command) -> bool {
    match command {
        Command::Tui | Command::Demo => false,
        Command::Logout => true,
    }
}

/// Installs the global subscriber. Keep the guard alive until exit so
/// buffered log lines are flushed.
pub fn init(settings: &Settings) -> Result<WorkerGuard, LoggerError> {
    tgrs_app::logger::init(&settings.logging, logs_to_terminal(&settings.command))
}

/// Builds the subscriber without installing it.
pub fn subscriber(
    settings: &Settings,
) -> Result<(impl Subscriber + Send + Sync + use<>, WorkerGuard), LoggerError> {
    tgrs_app::logger::subscriber(&settings.logging, logs_to_terminal(&settings.command))
}
