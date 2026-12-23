//! `tracing` subscriber setup: delegates to `tgrs-app::logger`.

use tracing::Subscriber;
use tracing_appender::non_blocking::WorkerGuard;

use crate::settings::{Command, Settings};

pub use tgrs_app::logger::{FILE_PREFIX, FILE_SUFFIX, LoggerError, level_filter, stderr_filter};

/// Installs the global subscriber. Keep the guard alive until exit so
/// buffered log lines are flushed.
pub fn init(settings: &Settings) -> Result<WorkerGuard, LoggerError> {
    tgrs_app::logger::init(&settings.logging, settings.command != Command::Tui)
}

/// Builds the subscriber without installing it.
pub fn subscriber(
    settings: &Settings,
) -> Result<(impl Subscriber + Send + Sync + use<>, WorkerGuard), LoggerError> {
    tgrs_app::logger::subscriber(&settings.logging, settings.command != Command::Tui)
}
