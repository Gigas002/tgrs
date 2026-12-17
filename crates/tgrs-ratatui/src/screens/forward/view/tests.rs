use ratatui::{Terminal, backend::TestBackend};

use super::*;
use crate::ui::{tests::buffer_lines, text_input::TextInput};

#[test]
fn the_chats_sit_under_the_input_and_the_option() {
    let vm = ForwardVm {
        title: "Forward message".to_owned(),
        prompt: "To: ".to_owned(),
        input: TextInput::default(),
        option: "[ ] without the original author".to_owned(),
        chats: vec!["👤 Ferris".to_owned(), "👥 Rust".to_owned()],
        empty: None,
        selected: 1,
        offset: 0,
        rows: 2,
        hint: "keys".to_owned(),
        focused: false,
    };
    let mut terminal = Terminal::new(TestBackend::new(60, 12)).unwrap();
    let mut drawn = None;
    terminal
        .draw(|frame| drawn = Some(draw(frame, frame.area(), &Theme::default(), &vm)))
        .unwrap();
    let (popup, list_y) = drawn.unwrap();
    assert_eq!(popup.height, 9);
    let lines = buffer_lines(terminal.backend().buffer());
    let at = |y: u16| lines[usize::from(y)].clone();
    assert!(at(list_y).contains("Ferris"), "{lines:?}");
    assert!(at(list_y + 1).contains("Rust"), "{lines:?}");
    assert!(at(list_y + 3).contains("keys"), "{lines:?}");
}
