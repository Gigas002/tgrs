//! Windows' own file dialog.

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

/// How often `stop` is checked while the dialog is open.
const POLL: Duration = Duration::from_millis(200);

/// Shows the dialog titled `title` to pick files, several at once, and waits for the answer:
/// none if it was closed. Once `stop` says so the answer is no longer waited for; the dialog
/// itself can't be closed from here.
pub async fn pick_files<F: Fn() -> bool>(title: &str, stop: F) -> Option<Vec<PathBuf>> {
    let mut picked = std::pin::pin!(rfd::AsyncFileDialog::new().set_title(title).pick_files());
    loop {
        tokio::select! {
            files = &mut picked => {
                return files.map(|files| {
                    files.iter().map(|file| Path::to_path_buf(file.path())).collect()
                });
            }
            () = tokio::time::sleep(POLL) => {
                if stop() {
                    return None;
                }
            }
        }
    }
}
