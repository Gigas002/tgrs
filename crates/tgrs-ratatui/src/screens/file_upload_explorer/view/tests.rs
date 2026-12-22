use ratatui::{Terminal, backend::TestBackend};

use super::*;
use crate::ui::tests::buffer_lines;

#[test]
fn the_selection_and_keys_sit_under_the_files() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("photo.jpg"), b"").unwrap();
    let theme = Theme::default();
    let explorer = Explorer::new(dir.path().to_path_buf(), &theme, |n| n.to_string()).unwrap();
    let vm = ExplorerVm {
        title: "Files".to_owned(),
        selected: "Selected: photo.jpg (file)".to_owned(),
        hint: "keys".to_owned(),
    };
    let mut terminal = Terminal::new(TestBackend::new(60, 12)).unwrap();
    let mut popup = Rect::default();
    terminal
        .draw(|frame| popup = draw(frame, frame.area(), &theme, &vm, &explorer))
        .unwrap();
    assert_eq!(popup, Rect::new(0, 0, 60, 12));
    let lines = buffer_lines(terminal.backend().buffer());
    assert!(lines[0].contains("Files"), "{lines:?}");
    assert!(
        lines
            .iter()
            .any(|line| line.contains("photo.jpg") && !line.contains("Selected")),
        "{lines:?}"
    );
    // The hint's three rows end above the bottom border
    assert!(
        lines[8].contains("Selected: photo.jpg (file)  keys"),
        "{lines:?}"
    );
}
