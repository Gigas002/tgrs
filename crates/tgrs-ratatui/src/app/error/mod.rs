use std::io;

use tokio::sync::mpsc::error::SendError;

use tgrs_app::bridge::ConnectError;

use crate::settings::SettingsError;

/// Why the app stopped.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// Terminal or file IO failed.
    #[error(transparent)]
    Io(#[from] io::Error),

    /// The settings couldn't be resolved.
    #[error(transparent)]
    Settings(#[from] SettingsError),

    /// The receiving side of a channel is gone, i.e. the app is shutting down.
    #[error("channel closed")]
    ChannelClosed,

    /// An action that can't be done here.
    #[error("invalid action: {0}")]
    InvalidAction(String),

    /// A key that can't be parsed.
    #[error("invalid key: {0}")]
    InvalidEvent(String),

    /// Telegram can't be used.
    #[error(transparent)]
    Connect(#[from] ConnectError),

    /// A command failed; the message says why.
    #[error("{0}")]
    Command(String),

    /// Sign-in was interrupted by Ctrl+C; exit with 130 after clean shutdown.
    #[error("interrupted")]
    Interrupted,
}

impl<T> From<SendError<T>> for AppError {
    fn from(_: SendError<T>) -> Self {
        Self::ChannelClosed
    }
}
