use super::*;

#[test]
fn a_missing_file_is_its_folder() {
    let dir = tempfile::tempdir().unwrap();
    let files = OwnFiles {
        config: dir.path().join("config.toml"),
        theme: dir.path().join("gone/theme.toml"),
    };
    assert_eq!(files.existing(OwnFile::Config), Some(dir.path()));
    std::fs::write(&files.config, "").unwrap();
    assert_eq!(files.existing(OwnFile::Config), Some(&*files.config));
    assert_eq!(files.existing(OwnFile::Theme), None);
}

#[tokio::test]
async fn only_what_other_programs_open_is_run() {
    let files = OwnFiles {
        config: PathBuf::new(),
        theme: "/nonexistent/theme.toml".into(),
    };
    let theme = open(&BackendCommand::OpenOwnFile(OwnFile::Theme), &files).await;
    let Some(BackendEvent::Status(told, true)) = theme else {
        panic!("{theme:?}");
    };
    assert!(told.contains("/nonexistent/theme.toml"), "{told}");
    let link = open(&BackendCommand::OpenUrl("javascript:1".into()), &files).await;
    assert!(matches!(link, Some(BackendEvent::Status(..))), "{link:?}");
    assert_eq!(open(&BackendCommand::OpenChat(1), &files).await, None);
}
