use ratatui::{Terminal, backend::TestBackend};

use super::*;
use crate::ui::tests::buffer_lines;

#[test]
fn the_pane_is_framed_and_titled() {
    let vm = PaneProps {
        title: "Archive".to_owned(),
        focused: false,
        empty: Some("No archived chats".to_owned()),
        rows: vec![],
    };
    let mut terminal = Terminal::new(TestBackend::new(30, 4)).unwrap();
    terminal
        .draw(|frame| {
            draw(
                frame,
                frame.area(),
                &Theme::default(),
                &vm,
                &mut ListState::default(),
            );
        })
        .unwrap();
    let lines = buffer_lines(terminal.backend().buffer());
    assert!(lines[0].starts_with("┌ Archive "), "{lines:?}");
    assert!(lines[2].contains("No archived chats"), "{lines:?}");
}
