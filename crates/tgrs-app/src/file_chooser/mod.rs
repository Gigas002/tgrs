//! Picking files to send in the system's own file dialog.

use std::path::PathBuf;
#[cfg(not(feature = "file-chooser"))]
use tgrs_i18n::t;

#[cfg(test)]
mod tests;

/// Why the desktop's file dialog couldn't be shown.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ChooserError {
    /// The system has none, e.g. no portal for it on the session bus.
    #[error("no file dialog: {0}")]
    Unavailable(String),
    /// It was shown but failed.
    #[error("the file dialog failed")]
    Failed,
}

/// What the dialog answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// Files were picked; the others are skipped, e.g. remote URIs.
    Picked(Vec<PathBuf>),
    /// The dialog was closed without picking anything.
    Cancelled,
}

/// A local `file://` URI as a path, e.g. `file:///home/me/a%20b.jpg`.
pub fn file_uri_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let path = rest.strip_prefix("localhost").unwrap_or(rest);
    if !path.starts_with('/') {
        return None;
    }
    #[cfg(windows)]
    let path = tgrs_windows::files::uri_path(path)?;
    percent_decode(path).map(PathBuf::from)
}

/// Decodes `%xx` escapes; None if they don't make UTF-8.
fn percent_decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(byte) = text
                .get(i + 1..i + 3)
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
        {
            decoded.push(byte);
            i += 3;
        } else {
            decoded.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(decoded).ok()
}

/// Shows the desktop's file dialog titled `title` to pick files to send,
/// several at once, and waits for the answer. Gives up, closing the dialog,
/// once `stop` says so.
#[cfg(feature = "file-chooser")]
pub async fn pick_files<F: Fn() -> bool>(title: &str, stop: F) -> Result<Answer, ChooserError> {
    match crate::platform::dialog::pick_files(title, stop, file_uri_path).await {
        Ok(picked) => Ok(picked.map_or(Answer::Cancelled, Answer::Picked)),
        Err(e) if e.kind() == std::io::ErrorKind::Unsupported => {
            Err(ChooserError::Unavailable(e.to_string()))
        }
        Err(_) => Err(ChooserError::Failed),
    }
}

/// Without the `file-chooser` feature there's no file dialog.
#[cfg(not(feature = "file-chooser"))]
pub async fn pick_files<F: Fn() -> bool>(_title: &str, _stop: F) -> Result<Answer, ChooserError> {
    Err(ChooserError::Unavailable(
        t!("file-chooser-needs-feature").to_owned(),
    ))
}
