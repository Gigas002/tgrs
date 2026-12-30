//! Windows' own file dialog.

use std::{
    io,
    path::{Path, PathBuf},
    time::Duration,
};

/// How often `stop` is checked while the dialog is open.
const POLL: Duration = Duration::from_millis(200);

/// Shows the dialog titled `title` to pick files, several at once, and waits for the answer:
/// none if it was closed. Once `stop` says so the answer is no longer waited for; the dialog
/// itself can't be closed from here. Windows gives paths, so there is nothing for `_to_path`,
/// which makes one of a URI on Linux.
pub async fn pick_files(
    title: &str,
    stop: impl Fn() -> bool,
    _to_path: impl Fn(&str) -> Option<PathBuf>,
) -> io::Result<Option<Vec<PathBuf>>> {
    if stop() {
        return Ok(None);
    }
    let mut picked = std::pin::pin!(rfd::AsyncFileDialog::new().set_title(title).pick_files());
    loop {
        tokio::select! {
            files = &mut picked => {
                return Ok(files.map(|files| {
                    files.iter().map(|file| Path::to_path_buf(file.path())).collect()
                }));
            }
            () = tokio::time::sleep(POLL) => {
                if stop() {
                    return Ok(None);
                }
            }
        }
    }
}
