use std::fs;

use ratatui::{Terminal, backend::TestBackend};

use super::*;

fn folder() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("photos")).unwrap();
    fs::write(dir.path().join("photos/cat.jpg"), b"").unwrap();
    fs::write(dir.path().join("notes.txt"), b"").unwrap();
    fs::write(dir.path().join(".hidden"), b"").unwrap();
    dir
}

#[test]
fn keys_move_through_the_folders() {
    let dir = folder();
    let mut explorer = Explorer::new(dir.path().to_owned(), &Theme::default(), |n| {
        format!("[{n} entries]")
    })
    .unwrap();
    assert_eq!(explorer.current().name, "../");
    explorer.handle(Key::Down).unwrap();
    let photos = explorer.current();
    assert!(photos.is_dir, "{photos:?}");
    assert_eq!(photos.path, dir.path().join("photos"));
    explorer.handle(Key::Right).unwrap();
    explorer.handle(Key::End).unwrap();
    assert_eq!(explorer.current().path, dir.path().join("photos/cat.jpg"));
    explorer.handle(Key::Left).unwrap();
    explorer.handle(Key::End).unwrap();
    assert_eq!(
        explorer.current().name,
        "notes.txt",
        "hidden files are hidden"
    );
    explorer.handle(Key::ToggleHidden).unwrap();
    explorer.handle(Key::Home).unwrap();
    explorer.handle(Key::Down).unwrap();
    explorer.handle(Key::Down).unwrap();
    assert_eq!(
        explorer.current().name,
        ".hidden",
        "folders first, then files"
    );
}

#[test]
fn a_folder_that_cant_be_read_leaves_it_where_it_was() {
    let dir = folder();
    let mut explorer = Explorer::new(dir.path().to_owned(), &Theme::default(), |n| {
        format!("[{n} entries]")
    })
    .unwrap();
    assert!(explorer.set_cwd(dir.path().join("missing")).is_err());
    explorer.handle(Key::Down).unwrap();
    assert_eq!(explorer.current().path, dir.path().join("photos"));
}

#[test]
fn it_shows_the_folder_and_how_many_entries() {
    let dir = folder();
    let explorer = Explorer::new(dir.path().to_owned(), &Theme::default(), |n| {
        format!("[{n} entries]")
    })
    .unwrap();
    let mut terminal = Terminal::new(TestBackend::new(60, 6)).unwrap();
    terminal
        .draw(|frame| explorer.render(frame, frame.area()))
        .unwrap();
    let buffer = terminal.backend().buffer();
    let row = |y: u16| -> String { (0..60).map(|x| buffer[(x, y)].symbol()).collect() };
    assert!(
        row(0).contains(&dir.path().display().to_string()),
        "{}",
        row(0)
    );
    assert!(row(1).contains("> ../"), "{}", row(1));
    // A dot at the start of a name hides nothing on Windows
    let count = if cfg!(windows) {
        "[4 entries]"
    } else {
        "[3 entries]"
    };
    assert!(row(5).contains(count), "{}", row(5));
}

#[test]
fn falls_back_when_starting_dir_does_not_exist() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("definitely-missing");
    let explorer = Explorer::new(missing, &Theme::default(), |n| format!("[{n}]")).unwrap();
    assert!(!explorer.current().name.is_empty());
}
