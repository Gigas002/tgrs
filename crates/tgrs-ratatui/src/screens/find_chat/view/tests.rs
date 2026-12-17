use ratatui::{Terminal, backend::TestBackend, layout::Position};

use super::*;
use crate::ui::{tests::buffer_lines, text_input::TextInput};

#[test]
fn the_input_and_its_note_are_framed_and_the_cursor_follows_the_text() {
    let mut input = TextInput::default();
    input.set("ferris");
    let vm = FindChatVm {
        title: "Find".to_owned(),
        prompt: "@ ".to_owned(),
        input,
        note: Note::Error("No one".to_owned()),
        focused: true,
    };
    let mut terminal = Terminal::new(TestBackend::new(60, 4)).unwrap();
    let mut popup = None;
    terminal
        .draw(|frame| popup = Some(draw(frame, frame.area(), &Theme::default(), &vm)))
        .unwrap();
    assert_eq!(popup, Some(Rect::new(2, 0, 56, 4)));
    let lines = buffer_lines(terminal.backend().buffer());
    assert!(lines[0].contains(" Find "), "{lines:?}");
    assert!(lines[1].starts_with("  │ @ ferris"), "{lines:?}");
    assert!(lines[2].starts_with("  │ No one"), "{lines:?}");
    terminal
        .backend_mut()
        .assert_cursor_position(Position::new(12, 1));
}
