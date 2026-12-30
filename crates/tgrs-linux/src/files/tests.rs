use super::*;

#[test]
fn programs_scripts_and_installers_are_programs() {
    for name in ["setup.sh", "app.AppImage", "tool.desktop", "x.jar", "a.EXE"] {
        assert!(is_executable_type(Path::new(name)), "{name}");
    }
    for name in ["clip.mp4", "archive.tar.gz", "README"] {
        assert!(!is_executable_type(Path::new(name)), "{name}");
    }
}

#[test]
fn a_uri_has_an_absolute_path() {
    assert_eq!(uri_path("/home/me/a.jpg"), Some("/home/me/a.jpg"));
    assert_eq!(uri_path("server/a.jpg"), None);
}

#[tokio::test]
async fn a_missing_file_is_not_opened() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("gone.txt");
    let error = open_file(&missing).await.unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::NotFound);
    assert!(
        error.to_string().contains("gone.txt"),
        "expected path in error, got: {error}"
    );
}

#[tokio::test]
async fn an_invalid_or_disallowed_url_is_not_opened() {
    let error = open_url("not a url").await.unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    let error = open_url("file:///etc/passwd").await.unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
}
