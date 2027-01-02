//! Downloads of message media that the user started, to follow and control.

use super::message::{Media, format_size};
use tgrs_i18n::t;

/// Backend-neutral file download progress update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileProgress {
    /// Backend file identifier.
    pub file_id: i32,
    /// Bytes downloaded so far.
    pub downloaded_size: i64,
    /// Exact file size, or `0` if unknown.
    pub size: i64,
    /// Estimated file size, or `0` if unknown.
    pub expected_size: i64,
    /// Local filesystem path once available.
    pub local_path: String,
    /// Whether the download has finished.
    pub is_downloading_completed: bool,
}

/// What to do with a file once it's downloaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferPurpose {
    /// Open it with the default application.
    Open,
    /// Copy it to the download directory.
    Save,
}

/// Where a download stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransferState {
    /// Downloading.
    Downloading,
    /// Stopped by the user; what was downloaded is kept to resume.
    Paused,
    /// Downloaded.
    Done,
    /// Stopped by the user and its partial data deleted.
    Cancelled,
    /// TDLib couldn't download it; why.
    Failed(String),
}

/// A download, as the downloads popup shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transfer {
    /// TDLib's file id.
    pub file_id: i32,
    /// The media, to start it again on resume.
    pub media: Media,
    /// Why it is downloaded.
    pub purpose: TransferPurpose,
    /// The file's name, as shown.
    pub name: String,
    /// Bytes downloaded so far.
    pub downloaded: i64,
    /// Total bytes; 0 when unknown.
    pub size: i64,
    /// Where it stands.
    pub state: TransferState,
    /// Order of starting, newer first in the list.
    pub started: u64,
}

impl Transfer {
    /// A download of `media` for `purpose`; `started` orders the list, newer first.
    pub fn new(media: Media, purpose: TransferPurpose, started: u64) -> Self {
        Transfer {
            file_id: media.file.id,
            name: media.suggested_file_name(),
            size: media.file.size,
            purpose,
            downloaded: 0,
            state: TransferState::Downloading,
            started,
            media,
        }
    }

    /// Done, cancelled or failed: it can't be paused or resumed.
    pub fn is_finished(&self) -> bool {
        matches!(
            self.state,
            TransferState::Done | TransferState::Cancelled | TransferState::Failed(_)
        )
    }

    /// How far along it is, 0-100; None when the size is unknown.
    pub fn percent(&self) -> Option<u8> {
        if self.state == TransferState::Done {
            return Some(100);
        }
        (self.size > 0).then(|| {
            let pct = i128::from(self.downloaded.clamp(0, self.size)) * 100 / i128::from(self.size);
            pct.clamp(0, 100) as u8
        })
    }

    /// How much of it is there, from 0 to 1; 0 when the size is unknown.
    pub fn part(&self) -> f32 {
        if self.size <= 0 {
            return 0.0;
        }
        (self.downloaded as f64 / self.size as f64).clamp(0.0, 1.0) as f32
    }

    /// The progress and state, e.g. `1.0 MiB / 4.0 MiB · 25% · paused`.
    pub fn status_text(&self) -> String {
        let amount = if self.size > 0 {
            format!(
                "{} / {}",
                format_size(self.downloaded),
                format_size(self.size)
            )
        } else {
            format_size(self.downloaded)
        };
        let state = match &self.state {
            TransferState::Downloading => t!("transfer-downloading").to_owned(),
            TransferState::Paused => t!("transfer-paused").to_owned(),
            TransferState::Done => {
                return t!(
                    "transfer-done",
                    size = format_size(self.size.max(self.downloaded))
                );
            }
            TransferState::Cancelled => return t!("transfer-cancelled").to_owned(),
            TransferState::Failed(why) => t!("transfer-failed", reason = why),
        };
        match self.percent() {
            Some(percent) => format!("{amount} · {percent}% · {state}"),
            None => format!("{amount} · {state}"),
        }
    }
}

#[cfg(test)]
mod tests;
