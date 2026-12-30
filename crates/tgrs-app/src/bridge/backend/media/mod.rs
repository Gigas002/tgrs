//! Files and the desktop: downloading, opening and saving media, previews, the clipboard
//! and the file dialog.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, atomic::Ordering},
};
use tgrs_i18n::t;

use tgrs_core::model::{Media, MediaKind, TransferPurpose, TransferState};

use super::Backend;
use crate::{
    bridge::types::{BackendCommand, BackendEvent},
    clipboard,
    file_chooser::{self, Answer, ChooserError},
    media,
};

impl Backend {
    pub(super) async fn run_media(&self, command: BackendCommand) {
        match command {
            BackendCommand::OpenMedia(message_id) => {
                self.fetch_of_message(message_id, TransferPurpose::Open)
                    .await;
            }
            BackendCommand::SaveMedia(message_id) => {
                self.fetch_of_message(message_id, TransferPurpose::Save)
                    .await;
            }
            BackendCommand::OpenMediaItem(media) => self.fetch(media, TransferPurpose::Open).await,
            BackendCommand::ResumeTransfer(file_id, purpose) => {
                if let Some(transfer) = self.store.transfer(file_id) {
                    self.fetch(transfer.media, purpose).await;
                }
            }
            BackendCommand::PauseTransfer(file_id) => {
                self.store
                    .set_transfer_state(file_id, TransferState::Paused);
                if let Err(e) = self.requests.files().pause(file_id).await {
                    self.store
                        .set_transfer_state(file_id, TransferState::Downloading);
                    self.error(t!("media-cant-pause", error = e.message));
                }
                self.changed(false, true);
            }
            BackendCommand::CancelTransfer(file_id) => {
                let before = self.store.transfer(file_id).map(|t| t.state);
                self.store
                    .set_transfer_state(file_id, TransferState::Cancelled);
                if let Err(e) = self.requests.files().cancel(file_id).await {
                    if let Some(state) = before {
                        self.store.set_transfer_state(file_id, state);
                    }
                    self.error(t!("media-cant-cancel", error = e.message));
                }
                self.changed(false, true);
            }
            BackendCommand::ClearFinishedTransfers => {
                self.store.clear_finished_transfers();
                self.changed(false, true);
            }
            BackendCommand::OpenUrl(target) => self.open_url(&target).await,
            BackendCommand::EnsureFileDownloaded { file_id, path } => {
                let file = self.local_file(file_id, path).await;
                self.file_ready(file_id, file);
            }
            BackendCommand::EnsureAnimationReady { file_id, path } => {
                let file = match self.local_file(file_id, path).await {
                    Ok(path) => playable_animation(file_id, path)
                        .await
                        .ok_or_else(|| t!("media-it-cant-be-converted").to_owned()),
                    Err(e) => Err(e),
                };
                self.file_ready(file_id, file);
            }
            BackendCommand::CopyText(text) => {
                self.copy(text, t!("media-copied-to-clipboard")).await
            }
            BackendCommand::CopyImage(message_id) => self.copy_image(message_id).await,
            BackendCommand::ShowInFolder(message_id) => self.show_in_folder(message_id).await,
            BackendCommand::PasteAttachment => self.paste_attachment().await,
            BackendCommand::PasteIfNoText => {
                let text = tokio::task::spawn_blocking(clipboard::text).await;
                if text.ok().flatten().is_none() {
                    self.paste_attachment().await;
                }
            }
            BackendCommand::PickFiles => self.pick_files().await,
            other => unreachable!("{other:?} isn't about files"),
        }
    }

    async fn fetch_of_message(&self, message_id: i64, purpose: TransferPurpose) {
        let media = self
            .store
            .get_message(message_id)
            .and_then(|message| message.media().cloned());
        match media {
            Some(media) => self.fetch(media, purpose).await,
            None => self.status(t!("media-none")),
        }
    }

    /// Downloads `media` if needed, then opens or saves it. Also resumes a paused download.
    async fn fetch(&self, media: Media, purpose: TransferPurpose) {
        let name = media.suggested_file_name();
        let Some(path) = self.local_path(&media, purpose).await else {
            return;
        };
        match purpose {
            TransferPurpose::Open => {
                self.status(t!("media-opening", name = name));
                match media::open_with_default_app(Path::new(&path)).await {
                    Ok(()) => self.status(t!("media-opened", name = name)),
                    Err(e) => self.error(t!(
                        "media-failed-to-open",
                        name = name,
                        error = e.to_string()
                    )),
                }
            }
            TransferPurpose::Save => {
                let dir = self.config.download_dir.clone();
                let file_name = name.clone();
                let saved = tokio::task::spawn_blocking(move || {
                    media::save_to_dir(Path::new(&path), &dir, &file_name)
                })
                .await;
                match saved {
                    Ok(Ok(dest)) => {
                        self.status(t!("media-saved-to", dest = dest.display().to_string()))
                    }
                    Ok(Err(e)) => self.error(t!(
                        "media-failed-to-save",
                        name = name,
                        error = e.to_string()
                    )),
                    Err(e) => tracing::error!("saving a file failed: {e}"),
                }
            }
        }
    }

    /// The file on disk, downloading it from Telegram first when needed. The download is
    /// followed in the downloads list; one paused or cancelled there ends quietly.
    async fn local_path(&self, media: &Media, purpose: TransferPurpose) -> Option<String> {
        let file = &media.file;
        if let Some(path) = file.downloaded_path().filter(|p| Path::new(p).is_file()) {
            return Some(path.to_owned());
        }
        let name = media.suggested_file_name();
        self.store.start_transfer(media, purpose);
        self.status(t!("media-downloading", name = name));
        self.changed(false, true);
        let result = self.requests.files().download(file.id).await;
        // Paused or cancelled meanwhile: not a failure
        let stopped = self
            .store
            .transfer(file.id)
            .is_some_and(|t| matches!(t.state, TransferState::Paused | TransferState::Cancelled));
        if stopped {
            return None;
        }
        let failure = match result {
            Ok(path) if !path.is_empty() => {
                self.store.set_transfer_state(file.id, TransferState::Done);
                self.changed(false, true);
                return Some(path);
            }
            Ok(_) => t!("media-no-file").to_owned(),
            Err(e) => e.message,
        };
        self.error(t!("media-failed-to-download", name = name, error = failure));
        self.store
            .set_transfer_state(file.id, TransferState::Failed(failure));
        self.changed(false, true);
        None
    }

    /// Opens a link in the default browser; links with unknown schemes are refused.
    async fn open_url(&self, target: &str) {
        let Some(url) = media::link_url(target) else {
            self.status(t!("media-not-a-web-link", target = target));
            return;
        };
        match media::open_url(&url).await {
            Ok(()) => self.status(t!("media-opened", name = url)),
            Err(e) => self.error(t!(
                "media-failed-to-open",
                name = url,
                error = e.to_string()
            )),
        }
    }

    /// A preview's file: `path` when it's there, else downloaded.
    async fn local_file(&self, file_id: i32, path: String) -> Result<PathBuf, String> {
        if !path.is_empty() && Path::new(&path).is_file() {
            return Ok(PathBuf::from(path));
        }
        match self.requests.files().download(file_id).await {
            Ok(path) if !path.is_empty() => Ok(PathBuf::from(path)),
            Ok(_) => Err(t!("media-no-file").to_owned()),
            Err(e) => Err(e.message),
        }
    }

    fn file_ready(&self, file_id: i32, file: Result<PathBuf, String>) {
        self.emit(match file {
            Ok(path) => BackendEvent::FileReady { file_id, path },
            Err(message) => BackendEvent::FileFailed { file_id, message },
        });
    }

    /// Puts `text` on the clipboard and says `done`.
    pub(super) async fn copy(&self, text: String, done: &str) {
        let copied = tokio::task::spawn_blocking(move || clipboard::set_text(text)).await;
        match copied {
            Ok(Ok(())) => self.status(done),
            Ok(Err(e)) => self.error(t!("media-cant-copy", error = e)),
            Err(e) => self.error(t!("media-cant-copy", error = e.to_string())),
        }
    }

    async fn copy_image(&self, message_id: i64) {
        let Some(media) = self
            .store
            .get_message(message_id)
            .and_then(|m| m.media().cloned())
        else {
            self.status(t!("media-none"));
            return;
        };
        if !matches!(media.kind, MediaKind::Photo | MediaKind::Sticker) {
            self.error(t!(
                "media-cant-copy",
                error = format!("cannot copy {} as an image", media.kind.label())
            ));
            return;
        }
        let Some(path) = self.local_path(&media, TransferPurpose::Open).await else {
            return;
        };
        let copied =
            tokio::task::spawn_blocking(move || media::copy_image_to_clipboard(Path::new(&path)))
                .await;
        match copied {
            Ok(Ok(())) => self.status(t!("media-image-copied")),
            Ok(Err(e)) => self.error(t!("media-cant-copy", error = e.to_string())),
            Err(e) => self.error(t!("media-cant-copy", error = e.to_string())),
        }
    }

    async fn show_in_folder(&self, message_id: i64) {
        let Some(media) = self
            .store
            .get_message(message_id)
            .and_then(|m| m.media().cloned())
        else {
            self.status(t!("media-none"));
            return;
        };
        let Some(path) = self.local_path(&media, TransferPurpose::Open).await else {
            return;
        };
        if let Err(e) = media::show_in_folder(Path::new(&path)).await {
            self.error(t!("media-cant-show-in-folder", error = e.to_string()));
        }
    }

    async fn paste_attachment(&self) {
        match tokio::task::spawn_blocking(crate::attachment::clipboard_attachments).await {
            Ok(Ok(paths)) if paths.is_empty() => self.status(t!("media-nothing-to-paste")),
            Ok(Ok(paths)) => self.files_picked(&paths),
            Ok(Err(e)) => self.error(e),
            Err(e) => self.error(t!("media-cant-paste", error = e.to_string())),
        }
    }

    fn files_picked(&self, paths: &[PathBuf]) {
        let paths = paths.iter().map(|p| p.display().to_string()).collect();
        self.emit(BackendEvent::FilesPicked(paths));
    }

    /// Shows the desktop's file dialog to pick files for the open chat.
    async fn pick_files(&self) {
        let chat_id = self.store.open_chat_id_i64();
        if chat_id == 0 {
            self.status(t!("media-send-no-chat"));
            return;
        }
        if self.dialog_open.swap(true, Ordering::AcqRel) {
            self.status(t!("media-dialog-open"));
            return;
        }
        let title = match self.store.name_of_open_chat_id() {
            Some(name) => t!("media-send-files-to", name = name),
            None => t!("media-send-files").to_owned(),
        };
        // Quitting closes the dialog
        let picked = file_chooser::pick_files(&title, || self.events.is_closed()).await;
        self.dialog_open.store(false, Ordering::Release);
        match picked {
            Ok(Answer::Picked(paths)) if paths.is_empty() => {
                self.status(t!("media-only-local-files"));
            }
            // Not to another chat opened while picking
            Ok(Answer::Picked(paths)) if self.store.open_chat_id_i64() == chat_id => {
                self.files_picked(&paths);
            }
            Ok(Answer::Picked(_)) => self.status(t!("media-send-other-chat")),
            Ok(Answer::Cancelled) => {}
            Err(e @ ChooserError::Unavailable(_)) => {
                tracing::warn!("{e}");
                self.emit(BackendEvent::NoFileDialog);
            }
            Err(e) => self.error(t!("media-cant-pick-files", error = e.to_string())),
        }
    }
}

/// `src` if toolkits can play it as it is, else converted to an animated WebP.
async fn playable_animation(file_id: i32, src: PathBuf) -> Option<PathBuf> {
    let native = src
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("gif") || e.eq_ignore_ascii_case("webp"));
    if native {
        Some(src)
    } else {
        transcode_animation_to_webp(file_id, src).await
    }
}

fn gif_cache_dir() -> PathBuf {
    match crate::platform::dirs::cache_home(&|name: &str| std::env::var_os(name)) {
        Some(cache) => cache.join("tgrs").join("gifs"),
        None => std::env::temp_dir().join("tgrs-gifs"),
    }
}

/// Maximum number of transcoded animated WebP files retained in the GIF cache.
const MAX_GIF_CACHE_FILES: usize = 128;
/// Upper bound on a single `ffmpeg` transcode before it is terminated.
const FFMPEG_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

/// Evicts oldest `.webp` files in `cache_dir` beyond [`MAX_GIF_CACHE_FILES`].
fn prune_gif_cache(cache_dir: &Path) {
    let Ok(entries) = std::fs::read_dir(cache_dir) else {
        return;
    };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("webp"))
        .filter_map(|p| {
            let modified = std::fs::metadata(&p).ok()?.modified().ok()?;
            Some((modified, p))
        })
        .collect();
    if files.len() <= MAX_GIF_CACHE_FILES {
        return;
    }
    files.sort_by_key(|(modified, _)| *modified);
    let excess = files.len() - MAX_GIF_CACHE_FILES;
    for (_, path) in files.into_iter().take(excess) {
        let _ = std::fs::remove_file(path);
    }
}

/// Transcodes a Telegram MP4/WebM animation ("GIF") into a cached animated WebP
/// so a GUI can play it frame by frame.
async fn transcode_animation_to_webp(file_id: i32, src: PathBuf) -> Option<PathBuf> {
    static SEM: std::sync::OnceLock<Arc<tokio::sync::Semaphore>> = std::sync::OnceLock::new();
    let cache_dir = gif_cache_dir();
    let dst = cache_dir.join(format!("{file_id}.webp"));
    if dst.is_file() {
        return Some(dst);
    }
    let sem = Arc::clone(SEM.get_or_init(|| Arc::new(tokio::sync::Semaphore::new(1))));
    let _permit = sem.acquire_owned().await.ok()?;
    if dst.is_file() {
        return Some(dst);
    }
    tokio::task::spawn_blocking(move || {
        std::fs::create_dir_all(&cache_dir).ok()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&cache_dir, std::fs::Permissions::from_mode(0o700));
        }
        let tmp = cache_dir.join(format!("{file_id}.tmp.webp"));
        let mut child = std::process::Command::new("ffmpeg")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .args(["-y", "-loglevel", "error", "-i"])
            .arg(&src)
            .args([
                "-vf",
                "fps=12,scale='min(256,iw)':-2:flags=lanczos",
                "-c:v",
                "libwebp_anim",
                "-loop",
                "0",
                "-quality",
                "72",
                "-an",
            ])
            .arg(&tmp)
            .spawn()
            .ok()?;
        let deadline = std::time::Instant::now() + FFMPEG_TIMEOUT;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) if std::time::Instant::now() >= deadline => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(50)),
                Err(_) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
            }
        };
        if status.is_some_and(|s| s.success()) && tmp.is_file() {
            if std::fs::rename(&tmp, &dst).is_ok() {
                prune_gif_cache(&cache_dir);
                Some(dst)
            } else {
                let _ = std::fs::remove_file(&tmp);
                None
            }
        } else {
            let _ = std::fs::remove_file(&tmp);
            None
        }
    })
    .await
    .ok()
    .flatten()
}
