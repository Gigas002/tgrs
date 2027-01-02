//! Local file cache, chunked downloader, pause/resume/cancel, expired file
//! reference refresh, and storage cache eviction for `tgrs-engine`.

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tgrs_core::client::Notification;
use tgrs_core::model::{ChatStorage, ClientError, FileProgress, StorageUsage, TransferState};
use tgrs_core::store::Store;
use tokio::sync::mpsc::UnboundedSender;

use crate::db::{CachedFileRecord, ENGINE_DB_FILENAME, EngineDb};
use crate::scheduler::{RequestLane, RequestScheduler, RpcFailureKind, classify_error};
use crate::transport::MtprotoTransport;

#[cfg(test)]
mod tests;

/// Default download chunk size (128 KiB, matching Telegram's `upload.getFile`
/// power-of-two rules AND CDN `FileHash.limit` 128 KiB block boundary).
pub const DEFAULT_CHUNK_SIZE: usize = 128 * 1024;
/// Upper bound on a single downloaded file (4 GiB Telegram Premium limit) to
/// guard against malformed transports that never signal EOF.
pub const MAX_DOWNLOAD_BYTES: i64 = 4 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DownloadControl {
    Running,
    Paused,
    Cancelled,
}

/// Manages `<database_dir>/files/` downloads, resume state, and cache cleanup.
#[derive(Debug, Clone)]
pub struct FileManager {
    database_dir: PathBuf,
    files_dir: PathBuf,
    chunk_size: usize,
    max_file_bytes: i64,
    store: Arc<Store>,
    db: EngineDb,
    transport: Arc<dyn MtprotoTransport>,
    scheduler: RequestScheduler,
    controls: Arc<Mutex<HashMap<i32, DownloadControl>>>,
    in_flight: Arc<Mutex<HashMap<i32, Arc<tokio::sync::Mutex<()>>>>>,
    notify: Arc<Mutex<Option<UnboundedSender<Notification>>>>,
}

impl FileManager {
    /// Creates a new file manager rooted at `<database_dir>/files`.
    pub fn new(
        database_dir: PathBuf,
        store: Arc<Store>,
        db: EngineDb,
        transport: Arc<dyn MtprotoTransport>,
        scheduler: RequestScheduler,
    ) -> Self {
        let files_dir = database_dir.join("files");
        Self {
            database_dir,
            files_dir,
            chunk_size: DEFAULT_CHUNK_SIZE,
            max_file_bytes: MAX_DOWNLOAD_BYTES,
            store,
            db,
            transport,
            scheduler,
            controls: Arc::new(Mutex::new(HashMap::new())),
            in_flight: Arc::new(Mutex::new(HashMap::new())),
            notify: Arc::new(Mutex::new(None)),
        }
    }

    fn file_lock(&self, file_id: i32) -> Arc<tokio::sync::Mutex<()>> {
        let mut map = self.in_flight.lock().unwrap();
        Arc::clone(
            map.entry(file_id)
                .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(()))),
        )
    }

    /// Overrides the chunk size (useful in tests to verify multi-chunk resume/pause).
    pub fn with_chunk_size(mut self, chunk_size: usize) -> Self {
        self.chunk_size = chunk_size.max(1);
        self
    }

    /// Overrides the maximum permitted download size (useful in tests).
    pub fn with_max_file_bytes(mut self, max_bytes: i64) -> Self {
        self.max_file_bytes = max_bytes.max(1);
        self
    }

    /// Attaches the UI notification channel for [`Notification::TransferChanged`].
    pub fn set_notifier(&self, notify: Option<UnboundedSender<Notification>>) {
        *self.notify.lock().unwrap() = notify;
    }

    fn part_path(&self, file_id: i32) -> PathBuf {
        self.files_dir.join(format!("file_{file_id}.part"))
    }

    fn final_path_with_ext(&self, file_id: i32, ext: &str) -> PathBuf {
        self.files_dir.join(format!("file_{file_id}.{ext}"))
    }

    fn emit_progress(&self, progress: &FileProgress) {
        if self.store.apply_file_progress(progress)
            && let Some(tx) = self.notify.lock().unwrap().as_ref()
        {
            let _ = tx.send(Notification::TransferChanged(progress.file_id));
        }
    }

    /// Pauses an active download, retaining partial data on disk for resume.
    pub async fn pause(&self, file_id: i32) -> Result<(), ClientError> {
        self.controls
            .lock()
            .unwrap()
            .insert(file_id, DownloadControl::Paused);
        self.store
            .set_transfer_state(file_id, TransferState::Paused);
        if let Some(tx) = self.notify.lock().unwrap().as_ref() {
            let _ = tx.send(Notification::TransferChanged(file_id));
        }
        Ok(())
    }

    /// Cancels a download and deletes any partial or cached data on disk.
    pub async fn cancel(&self, file_id: i32) -> Result<(), ClientError> {
        self.controls
            .lock()
            .unwrap()
            .insert(file_id, DownloadControl::Cancelled);
        let _ = fs::remove_file(self.part_path(file_id));
        if let Ok(Some(record)) = self.db.load_file(file_id).await
            && !record.local_path.is_empty()
        {
            let _ = fs::remove_file(&record.local_path);
        }
        let _ = fs::remove_file(self.final_path_with_ext(file_id, "bin"));
        self.db.delete_file(file_id).await?;
        self.store.set_files([file_id], false);
        self.store
            .set_transfer_state(file_id, TransferState::Cancelled);
        if let Some(tx) = self.notify.lock().unwrap().as_ref() {
            let _ = tx.send(Notification::TransferChanged(file_id));
        }
        Ok(())
    }

    /// Deletes the files of deleted messages from the cache.
    pub async fn remove(&self, file_ids: &[i32]) {
        for &file_id in file_ids {
            if let Err(err) = self.cancel(file_id).await {
                tracing::warn!(file_id, message = %err.message, "couldn't delete a message's file");
            }
        }
    }

    /// Downloads `file_id` (resuming from any `.part` file), automatically
    /// refreshing an expired `file_reference` once if Telegram returns
    /// `FILE_REFERENCE_EXPIRED`.
    pub async fn download(&self, file_id: i32) -> Result<String, ClientError> {
        // Serialize concurrent downloads of the same file_id so `.part` writes
        // and finalization never race or corrupt the downloaded bytes.
        let lock = self.file_lock(file_id);
        let _download_guard = lock.lock().await;

        if let Some(record) = self.db.load_file(file_id).await?
            && record.completed
            && Path::new(&record.local_path).is_file()
        {
            self.emit_progress(&FileProgress {
                file_id,
                downloaded_size: record.size.max(record.downloaded_size),
                size: record.size,
                expected_size: record.size,
                local_path: record.local_path.clone(),
                is_downloading_completed: true,
            });
            return Ok(record.local_path);
        }

        fs::create_dir_all(&self.files_dir)
            .map_err(|e| ClientError::new(0, format!("creating files dir: {e}")))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&self.files_dir, fs::Permissions::from_mode(0o700));
        }

        self.controls
            .lock()
            .unwrap()
            .insert(file_id, DownloadControl::Running);

        let part_path = self.part_path(file_id);
        let mut offset = fs::metadata(&part_path).map_or(0i64, |m| m.len() as i64);
        let block = self.chunk_size as i64;
        if offset > 0 && block > 0 {
            let aligned = offset - (offset % block);
            if aligned < offset {
                if let Ok(f) = OpenOptions::new().write(true).open(&part_path) {
                    let _ = f.set_len(aligned as u64);
                }
                offset = aligned;
            }
        }
        let mut refreshed_once = false;
        let mut total_size = 0i64;
        let chat_id = self.db.load_file(file_id).await?.map_or(0, |r| r.chat_id);

        loop {
            let control = self.controls.lock().unwrap().get(&file_id).copied();
            match control {
                Some(DownloadControl::Paused) => {
                    return Err(ClientError::new(0, "download paused"));
                }
                Some(DownloadControl::Cancelled) => {
                    let _ = fs::remove_file(&part_path);
                    self.db.delete_file(file_id).await?;
                    return Err(ClientError::new(0, "download cancelled"));
                }
                _ => {}
            }

            let transport = self.transport.clone();
            let chunk_limit = self.chunk_size;
            let chunk_res = self
                .scheduler
                .execute("upload.getFile", RequestLane::Media, || {
                    let t = transport.clone();
                    async move { t.download_file_chunk(file_id, offset, chunk_limit).await }
                })
                .await;

            let chunk = match chunk_res {
                Ok(c) => c,
                Err(err)
                    if classify_error(&err) == RpcFailureKind::FileReferenceExpired
                        && !refreshed_once =>
                {
                    refreshed_once = true;
                    let t = self.transport.clone();
                    self.scheduler
                        .execute("messages.refreshFileReference", RequestLane::Media, || {
                            let t = t.clone();
                            async move { t.refresh_file_reference(file_id).await }
                        })
                        .await?;
                    continue;
                }
                Err(err) => {
                    self.store
                        .set_transfer_state(file_id, TransferState::Failed(err.message.clone()));
                    if let Some(tx) = self.notify.lock().unwrap().as_ref() {
                        let _ = tx.send(Notification::TransferChanged(file_id));
                    }
                    return Err(err);
                }
            };

            if chunk.total_size > 0 {
                total_size = chunk.total_size;
            }
            if !chunk.bytes.is_empty() {
                let next_offset = offset.saturating_add(chunk.bytes.len() as i64);
                if next_offset > self.max_file_bytes {
                    let _ = fs::remove_file(&part_path);
                    self.db.delete_file(file_id).await?;
                    let err = ClientError::new(
                        0,
                        format!(
                            "file {file_id} exceeded maximum allowed size ({} bytes)",
                            self.max_file_bytes
                        ),
                    );
                    self.store
                        .set_transfer_state(file_id, TransferState::Failed(err.message.clone()));
                    if let Some(tx) = self.notify.lock().unwrap().as_ref() {
                        let _ = tx.send(Notification::TransferChanged(file_id));
                    }
                    return Err(err);
                }
                let mut opts = OpenOptions::new();
                opts.create(true).append(true);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    opts.mode(0o600);
                }
                let mut file = opts
                    .open(&part_path)
                    .map_err(|e| ClientError::new(0, format!("opening partial file: {e}")))?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = fs::set_permissions(&part_path, fs::Permissions::from_mode(0o600));
                }
                file.write_all(&chunk.bytes)
                    .map_err(|e| ClientError::new(0, format!("writing partial file: {e}")))?;
                offset = next_offset;
            }

            let now = unix_now();
            if chunk.eof || chunk.bytes.is_empty() {
                if !part_path.exists() {
                    let mut opts = OpenOptions::new();
                    opts.create(true).write(true);
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::OpenOptionsExt;
                        opts.mode(0o600);
                    }
                    let _ = opts
                        .open(&part_path)
                        .map_err(|e| ClientError::new(0, format!("creating empty file: {e}")))?;
                }
                let ext = sniff_file_extension(&part_path);
                let final_path = self.final_path_with_ext(file_id, ext);
                fs::rename(&part_path, &final_path)
                    .map_err(|e| ClientError::new(0, format!("finalizing file: {e}")))?;
                let local_path = final_path.to_string_lossy().into_owned();
                let final_size = total_size.max(offset);
                self.db
                    .upsert_file(&CachedFileRecord {
                        file_id,
                        chat_id,
                        local_path: local_path.clone(),
                        size: final_size,
                        downloaded_size: offset,
                        completed: true,
                        last_accessed: now,
                    })
                    .await?;
                self.controls.lock().unwrap().remove(&file_id);
                self.emit_progress(&FileProgress {
                    file_id,
                    downloaded_size: offset,
                    size: final_size,
                    expected_size: final_size,
                    local_path: local_path.clone(),
                    is_downloading_completed: true,
                });
                return Ok(local_path);
            }

            self.db
                .upsert_file(&CachedFileRecord {
                    file_id,
                    chat_id,
                    local_path: part_path.to_string_lossy().into_owned(),
                    size: total_size,
                    downloaded_size: offset,
                    completed: false,
                    last_accessed: now,
                })
                .await?;
            self.emit_progress(&FileProgress {
                file_id,
                downloaded_size: offset,
                size: total_size,
                expected_size: total_size,
                local_path: part_path.to_string_lossy().into_owned(),
                is_downloading_completed: false,
            });
            tokio::task::yield_now().await;
        }
    }

    /// Computes disk usage across cached files and `engine.db`.
    pub async fn storage_usage(&self) -> Result<StorageUsage, ClientError> {
        let records = self.db.load_all_files().await?;
        let mut by_chat: HashMap<i64, (i64, i32)> = HashMap::new();
        let mut files_size = 0i64;
        let mut file_count = 0i32;

        for rec in records {
            let bytes = fs::metadata(&rec.local_path)
                .map(|m| m.len() as i64)
                .unwrap_or(rec.downloaded_size);
            files_size += bytes;
            file_count += 1;
            let entry = by_chat.entry(rec.chat_id).or_default();
            entry.0 += bytes;
            entry.1 += 1;
        }

        let mut chats: Vec<ChatStorage> = by_chat
            .into_iter()
            .map(|(chat_id, (size, count))| ChatStorage {
                chat_id,
                title: self.store.name_from_chats(chat_id).unwrap_or_default(),
                size,
                count,
            })
            .collect();
        chats.sort_by_key(|c| std::cmp::Reverse(c.size));

        let db_path = self.database_dir.join(ENGINE_DB_FILENAME);
        let database_size = fs::metadata(&db_path).map_or(0, |m| m.len() as i64);

        Ok(StorageUsage {
            files_size,
            file_count,
            database_size,
            log_size: 0,
            chats,
        })
    }

    /// Deletes cached files for `chat_id` (or all chats when `None`), returning bytes freed.
    pub async fn clear_cache(&self, chat_id: Option<i64>) -> Result<i64, ClientError> {
        let removed = self.db.clear_files_for_chat(chat_id).await?;
        let mut freed = 0i64;
        for rec in removed {
            freed += remove_file_and_size(&rec.local_path, rec.downloaded_size);
            self.store.set_files([rec.file_id], false);
        }
        Ok(freed)
    }

    /// Evicts oldest cached files until total size `<= max_size` and age `<= max_age` seconds.
    pub async fn trim_cache(&self, max_size: i64, max_age: i32) -> Result<i64, ClientError> {
        let mut records = self.db.load_all_files().await?;
        // Oldest accessed first so we evict LRU entries first.
        records.sort_by_key(|r| r.last_accessed);

        let now = unix_now();
        let mut total: i64 = records
            .iter()
            .map(|r| {
                fs::metadata(&r.local_path)
                    .map(|m| m.len() as i64)
                    .unwrap_or(r.downloaded_size)
            })
            .sum();

        let mut freed = 0i64;
        for rec in records {
            let expired = max_age > 0 && now.saturating_sub(rec.last_accessed) > i64::from(max_age);
            let over_budget = max_size >= 0 && total > max_size;
            if !expired && !over_budget {
                continue;
            }
            let bytes = remove_file_and_size(&rec.local_path, rec.downloaded_size);
            self.db.delete_file(rec.file_id).await?;
            self.store.set_files([rec.file_id], false);
            total = (total - bytes).max(0);
            freed += bytes;
        }
        Ok(freed)
    }
}

fn remove_file_and_size(path: &str, fallback_bytes: i64) -> i64 {
    let bytes = fs::metadata(path)
        .map(|m| m.len() as i64)
        .unwrap_or(fallback_bytes);
    let _ = fs::remove_file(path);
    bytes
}

fn sniff_file_extension(path: &Path) -> &'static str {
    use std::io::Read;
    let Ok(mut f) = fs::File::open(path) else {
        return "bin";
    };
    let mut header = [0u8; 16];
    let n = f.read(&mut header).unwrap_or(0);
    let h = &header[..n];
    if h.len() >= 3 && h[..3] == [0xFF, 0xD8, 0xFF] {
        "jpg"
    } else if h.len() >= 8 && h[..8] == [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A] {
        "png"
    } else if h.len() >= 12 && &h[..4] == b"RIFF" && &h[8..12] == b"WEBP" {
        "webp"
    } else if h.len() >= 6 && (&h[..6] == b"GIF87a" || &h[..6] == b"GIF89a") {
        "gif"
    } else if h.len() >= 8 && &h[4..8] == b"ftyp" {
        "mp4"
    } else if h.len() >= 4 && &h[..4] == b"OggS" {
        "ogg"
    } else {
        "bin"
    }
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}
