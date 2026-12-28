use super::*;

/// A fake editor: `sh` running a script of `body` with the file as `$1`. `sh` reads the
/// script rather than running it as a program: a file just written can't be executed
/// while a process forked meanwhile by another test still holds it open for writing
/// ("Text file busy").
#[cfg(unix)]
fn editor(dir: &Path, body: &str) -> Vec<String> {
    let path = dir.join("editor.sh");
    fs::write(&path, format!("{body}\n")).unwrap();
    vec!["/bin/sh".to_owned(), path.display().to_string()]
}

fn temp_files(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("tgrs-message-"))
        })
        .collect()
}

#[cfg(unix)]
#[test]
fn the_edited_text_comes_back_without_trailing_newlines() {
    let dir = tempfile::tempdir().unwrap();
    let command = editor(dir.path(), r#"printf 'hello\nworld\n\n' > "$1""#);
    let text = edit_text(&command, "old", dir.path()).unwrap();
    assert_eq!(text, "hello\nworld");
}

#[cfg(unix)]
#[test]
fn the_editor_gets_the_text_in_a_private_file_deleted_after() {
    let dir = tempfile::tempdir().unwrap();
    let seen = dir.path().join("seen");
    let command = editor(
        dir.path(),
        &format!(
            r#"stat -c %a "$1" > {seen}; cat "$1" >> {seen}; echo ' and more' >> "$1""#,
            seen = seen.display()
        ),
    );
    let text = edit_text(&command, "привет 👋", dir.path()).unwrap();
    assert_eq!(text, "привет 👋 and more");
    assert_eq!(fs::read_to_string(&seen).unwrap(), "600\nпривет 👋");
    assert!(temp_files(dir.path()).is_empty());
}

#[cfg(unix)]
#[test]
fn arguments_come_before_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let mut command = editor(dir.path(), r#"printf '%s|' "$@" > "$2""#);
    command.push("--wait".into());
    let text = edit_text(&command, "", dir.path()).unwrap();
    assert!(text.starts_with("--wait|"), "{text}");
    assert!(text.contains("tgrs-message-"), "{text}");
}

#[cfg(unix)]
#[test]
fn a_failed_editor_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let command = editor(dir.path(), r#"echo changed > "$1"; exit 3"#);
    let err = edit_text(&command, "old", dir.path()).unwrap_err();
    assert!(matches!(err, EditorError::Failed { .. }), "{err}");
    assert!(err.to_string().contains("unchanged"), "{err}");
    assert!(temp_files(dir.path()).is_empty());
}

#[test]
fn a_missing_editor_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let command = vec!["/nonexistent/editor".to_owned()];
    let err = edit_text(&command, "old", dir.path()).unwrap_err();
    assert!(
        err.to_string().starts_with("can't run /nonexistent/editor"),
        "{err}"
    );
    assert!(temp_files(dir.path()).is_empty());
    assert!(matches!(
        edit_text(&[], "old", dir.path()),
        Err(EditorError::NoEditor)
    ));
}

#[test]
fn an_unwritable_directory_is_reported() {
    let err = edit_text(&["true".to_owned()], "old", Path::new("/nonexistent")).unwrap_err();
    assert!(matches!(err, EditorError::TempFile(_)), "{err}");
}

/// A fake editor for Windows: `cmd` running a batch file of `body` with the file as `%1`.
#[cfg(windows)]
fn batch_editor(dir: &Path, body: &str) -> Vec<String> {
    let path = dir.join("editor.cmd");
    fs::write(&path, format!("@echo off\r\n{body}\r\n")).unwrap();
    vec!["cmd".into(), "/C".into(), path.display().to_string()]
}

#[cfg(windows)]
#[test]
fn the_text_is_edited_on_windows_too() {
    let dir = tempfile::tempdir().unwrap();
    let command = batch_editor(dir.path(), "echo  and more>>%1");
    let text = edit_text(&command, "привет 👋", dir.path()).unwrap();
    assert_eq!(text, "привет 👋 and more");
    assert!(temp_files(dir.path()).is_empty());
}

#[cfg(windows)]
#[test]
fn a_failed_editor_changes_nothing_on_windows_too() {
    let dir = tempfile::tempdir().unwrap();
    let command = batch_editor(dir.path(), "echo changed>%1\r\nexit /b 3");
    let err = edit_text(&command, "old", dir.path()).unwrap_err();
    assert!(matches!(err, EditorError::Failed { .. }), "{err}");
    assert!(temp_files(dir.path()).is_empty());
}
