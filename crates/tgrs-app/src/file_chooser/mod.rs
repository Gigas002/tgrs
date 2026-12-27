//! Picking files to send in the desktop's own file dialog, through the XDG
//! desktop portal (`org.freedesktop.portal.FileChooser`) on the session
//! D-Bus: GNOME, KDE and wlroots desktops each show their native dialog. On Windows it is the
//! system's own.

use std::path::PathBuf;
#[cfg(not(feature = "file-chooser"))]
use tgrs_i18n::t;

#[cfg(test)]
mod tests;

/// Why the desktop's file dialog couldn't be shown.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ChooserError {
    /// No session bus or no portal implementing the file chooser.
    #[error("no file dialog: {0}")]
    Unavailable(String),
    /// The portal showed the dialog but failed.
    #[error("the file dialog failed")]
    Failed,
}

/// What the portal answered (`org.freedesktop.portal.Request.Response`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// Files were picked; the others are skipped, e.g. remote URIs.
    Picked(Vec<PathBuf>),
    /// The dialog was closed without picking anything.
    Cancelled,
}

/// The portal's answer from its response code (0 picked, 1 cancelled,
/// 2 failed) and the `uris` it returned. Only local files are kept.
pub fn answer(response: u32, uris: &[String]) -> Result<Answer, ChooserError> {
    match response {
        0 => Ok(Answer::Picked(
            uris.iter().filter_map(|uri| file_uri_path(uri)).collect(),
        )),
        1 => Ok(Answer::Cancelled),
        _ => Err(ChooserError::Failed),
    }
}

/// A local `file://` URI as a path, e.g. `file:///home/me/a%20b.jpg`.
pub fn file_uri_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let path = rest.strip_prefix("localhost").unwrap_or(rest);
    if !path.starts_with('/') {
        return None;
    }
    // `/C:/a.jpg` is `C:/a.jpg`
    #[cfg(windows)]
    let path = match path.as_bytes() {
        [_, drive, b':', b'/', ..] if drive.is_ascii_alphabetic() => &path[1..],
        _ => return None,
    };
    percent_decode(path).map(PathBuf::from)
}

/// The path of a local file as the `file://` URI that [`file_uri_path`] reads.
#[cfg(windows)]
pub(crate) fn file_uri(path: &std::path::Path) -> String {
    let path = path.to_string_lossy().replace('%', "%25");
    format!("file:///{}", path.replace('\\', "/"))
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

/// The object path of the request the portal makes for a call from the bus
/// name `sender` (e.g. `:1.42`) with `token`, known before the call so that
/// its answer can't be missed.
pub fn request_path(sender: &str, token: &str) -> String {
    let sender = sender.trim_start_matches(':').replace('.', "_");
    format!("/org/freedesktop/portal/desktop/request/{sender}/{token}")
}

#[cfg(all(feature = "file-chooser", not(windows)))]
mod portal {
    use std::time::Duration;

    use ashpd::desktop::{ResponseError, file_chooser::SelectedFiles};

    use super::{Answer, ChooserError, file_uri_path};

    /// How often `stop` is checked while the dialog is open.
    const POLL: Duration = Duration::from_millis(200);

    fn map_error(e: ashpd::Error) -> ChooserError {
        match e {
            ashpd::Error::Response(ResponseError::Cancelled) => {
                // Handled directly below, but kept here defensively.
                ChooserError::Failed
            }
            ashpd::Error::Response(ResponseError::Other) => ChooserError::Failed,
            other => ChooserError::Unavailable(other.to_string()),
        }
    }

    /// Shows the dialog titled `title` to pick files, several at once, and
    /// waits for the answer. Gives up, closing the dialog, once `stop`
    /// says so.
    pub async fn pick_files<F: Fn() -> bool>(title: &str, stop: F) -> Result<Answer, ChooserError> {
        let request = SelectedFiles::open_file()
            .title(title)
            .multiple(true)
            .modal(true)
            .send()
            .await
            .map_err(map_error)?;

        let mut response_fut = std::pin::pin!(async { request.response() });
        loop {
            tokio::select! {
                res = &mut response_fut => {
                    return match res {
                        Ok(files) => Ok(Answer::Picked(
                            files
                                .uris()
                                .iter()
                                .filter_map(|uri| file_uri_path(uri.as_str()))
                                .collect(),
                        )),
                        Err(ashpd::Error::Response(ResponseError::Cancelled)) => Ok(Answer::Cancelled),
                        Err(e) => Err(map_error(e)),
                    };
                }
                () = tokio::time::sleep(POLL) => {
                    if stop() {
                        let _ = request.close().await;
                        return Ok(Answer::Cancelled);
                    }
                }
            }
        }
    }
}

#[cfg(all(feature = "file-chooser", windows))]
mod dialog {
    use std::{path::Path, time::Duration};

    use super::{Answer, ChooserError};

    /// How often `stop` is checked while the dialog is open.
    const POLL: Duration = Duration::from_millis(200);

    /// Shows Windows' dialog titled `title` to pick files, several at once, and waits for the
    /// answer. Once `stop` says so the answer is no longer waited for; the dialog itself
    /// can't be closed from here.
    pub async fn pick_files<F: Fn() -> bool>(title: &str, stop: F) -> Result<Answer, ChooserError> {
        let mut picked = std::pin::pin!(rfd::AsyncFileDialog::new().set_title(title).pick_files());
        loop {
            tokio::select! {
                files = &mut picked => {
                    return Ok(files.map_or(Answer::Cancelled, |files| {
                        Answer::Picked(files.iter().map(|f| Path::to_path_buf(f.path())).collect())
                    }));
                }
                () = tokio::time::sleep(POLL) => {
                    if stop() {
                        return Ok(Answer::Cancelled);
                    }
                }
            }
        }
    }
}

/// Shows the desktop's file dialog titled `title` to pick files to send,
/// several at once, and waits for the answer. Gives up, closing the dialog,
/// once `stop` says so.
#[cfg(feature = "file-chooser")]
pub async fn pick_files<F: Fn() -> bool>(title: &str, stop: F) -> Result<Answer, ChooserError> {
    #[cfg(not(windows))]
    return portal::pick_files(title, stop).await;
    #[cfg(windows)]
    return dialog::pick_files(title, stop).await;
}

/// Without the `file-chooser` feature there's no file dialog.
#[cfg(not(feature = "file-chooser"))]
pub async fn pick_files<F: Fn() -> bool>(_title: &str, _stop: F) -> Result<Answer, ChooserError> {
    Err(ChooserError::Unavailable(
        t!("file-chooser-needs-feature").to_owned(),
    ))
}
