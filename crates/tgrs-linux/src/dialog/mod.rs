//! The desktop's own file dialog, through the XDG desktop portal
//! (`org.freedesktop.portal.FileChooser`) on the session D-Bus: KDE, COSMIC and wlroots desktops
//! each show theirs.

use std::{io, path::PathBuf, time::Duration};

use ashpd::desktop::{ResponseError, file_chooser::SelectedFiles};

#[cfg(test)]
mod tests;

/// How often `stop` is checked while the dialog is open.
const POLL: Duration = Duration::from_millis(200);

/// [`io::ErrorKind::Unsupported`] when there is no session bus or no portal with a file dialog.
fn to_io_error(e: ashpd::Error) -> io::Error {
    match e {
        ashpd::Error::Response(_) => io::Error::other(e),
        _ => io::Error::new(io::ErrorKind::Unsupported, e),
    }
}

/// Shows the dialog titled `title` to pick files, several at once, and waits for the answer:
/// none if it was closed. The portal answers with URIs, of which those `to_path` makes a path
/// of are kept. Gives up, closing the dialog, once `stop` says so.
///
/// The error's kind is [`io::ErrorKind::Unsupported`] when the desktop has no file dialog.
pub async fn pick_files(
    title: &str,
    stop: impl Fn() -> bool,
    to_path: impl Fn(&str) -> Option<PathBuf>,
) -> io::Result<Option<Vec<PathBuf>>> {
    let request = SelectedFiles::open_file()
        .title(title)
        .multiple(true)
        .modal(true)
        .send()
        .await
        .map_err(to_io_error)?;

    let mut response = std::pin::pin!(async { request.response() });
    loop {
        tokio::select! {
            answer = &mut response => {
                return match answer {
                    Ok(files) => Ok(Some(
                        files.uris().iter().filter_map(|uri| to_path(uri.as_str())).collect(),
                    )),
                    Err(ashpd::Error::Response(ResponseError::Cancelled)) => Ok(None),
                    Err(e) => Err(to_io_error(e)),
                };
            }
            () = tokio::time::sleep(POLL) => {
                if stop() {
                    let _ = request.close().await;
                    return Ok(None);
                }
            }
        }
    }
}
