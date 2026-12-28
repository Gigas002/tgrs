use std::sync::Arc;

use tgrs_core::model::{Media, MediaFile, MediaKind, TransferPurpose, TransferState};
use tgrs_core::store::Store;

use crate::db::EngineDb;
use crate::scheduler::RequestScheduler;
use crate::transport::fake::FakeTransport;

use super::*;

fn sample_media(file_id: i32, size: i64) -> Media {
    Media {
        kind: MediaKind::Document,
        file: MediaFile {
            id: file_id,
            local_path: String::new(),
            is_downloaded: false,
            size,
        },
        file_name: "report.pdf".into(),
        mime_type: "application/pdf".into(),
        duration_secs: 0,
        width: 0,
        height: 0,
        minithumbnail: None,
        preview: None,
        thumbnail: None,
    }
}

#[tokio::test]
async fn downloads_with_expired_reference_refresh_and_reports_progress() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::default());
    let db = EngineDb::memory();
    let transport = Arc::new(FakeTransport::new());
    let payload: Vec<u8> = (0..1000u32).map(|i| (i % 251) as u8).collect();
    {
        let mut s = transport.state();
        s.files.insert(7, payload.clone());
        s.expired_file_refs.insert(7);
    }

    let manager = FileManager::new(
        dir.path().to_path_buf(),
        store.clone(),
        db.clone(),
        transport.clone(),
        RequestScheduler::new(),
    )
    .with_chunk_size(256);

    store.start_transfer(
        &sample_media(7, payload.len() as i64),
        TransferPurpose::Save,
    );
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    manager.set_notifier(Some(tx));

    let path = manager.download(7).await.unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), payload);
    assert_eq!(transport.state().file_ref_refreshes.get(&7), Some(&1));

    let transfer = store.transfer(7).unwrap();
    assert_eq!(transfer.state, TransferState::Done);
    assert_eq!(transfer.downloaded, payload.len() as i64);
    assert!(rx.try_recv().is_ok());

    // Subsequent download hits local cache without refetching.
    let cached = manager.download(7).await.unwrap();
    assert_eq!(cached, path);
}

#[tokio::test]
async fn resumes_from_partial_file_and_cancel_deletes_partial_data() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::default());
    let db = EngineDb::memory();
    let transport = Arc::new(FakeTransport::new());
    let payload = b"0123456789abcdefghij".to_vec();
    transport.state().files.insert(9, payload.clone());

    let manager = FileManager::new(
        dir.path().to_path_buf(),
        store.clone(),
        db.clone(),
        transport.clone(),
        RequestScheduler::new(),
    )
    .with_chunk_size(5);

    // Pre-seed partial file with the first 10 bytes (simulating paused download).
    std::fs::create_dir_all(dir.path().join("files")).unwrap();
    std::fs::write(dir.path().join("files/file_9.part"), &payload[..10]).unwrap();

    let path = manager.download(9).await.unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), payload);

    // Storage usage & cache clear reclaim bytes.
    let usage = manager.storage_usage().await.unwrap();
    assert_eq!(usage.file_count, 1);
    assert_eq!(usage.files_size, payload.len() as i64);

    let freed = manager.clear_cache(None).await.unwrap();
    assert_eq!(freed, payload.len() as i64);
    assert!(!Path::new(&path).exists());

    // Cancel removes partial file and DB record.
    std::fs::write(dir.path().join("files/file_12.part"), b"partial").unwrap();
    manager.cancel(12).await.unwrap();
    assert!(!dir.path().join("files/file_12.part").exists());
}

#[tokio::test]
async fn rejects_download_exceeding_max_file_bytes_and_restricts_unix_permissions() {
    // Regression: unbounded downloads previously kept appending without a size limit,
    // and engine files inherited default umask instead of owner-only 0600/0700.
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::default());
    let db = EngineDb::memory();
    let transport = Arc::new(FakeTransport::new());
    transport.state().files.insert(50, vec![0xAA; 1024]);
    transport.state().files.insert(51, vec![0xBB; 32]);

    let manager = FileManager::new(
        dir.path().to_path_buf(),
        store,
        db,
        transport,
        RequestScheduler::new(),
    )
    .with_chunk_size(128)
    .with_max_file_bytes(256);

    let err = manager.download(50).await.unwrap_err();
    assert!(
        err.message.contains("exceeded maximum allowed size"),
        "{err}"
    );
    assert!(!dir.path().join("files/file_50.part").exists());

    let ok_path = manager.download(51).await.unwrap();
    assert!(std::path::Path::new(&ok_path).is_file());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let file_mode = std::fs::metadata(&ok_path).unwrap().permissions().mode() & 0o777;
        let dir_mode = std::fs::metadata(dir.path().join("files"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(file_mode, 0o600);
        assert_eq!(dir_mode, 0o700);
    }
}
