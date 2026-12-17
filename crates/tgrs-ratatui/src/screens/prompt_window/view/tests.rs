use ratatui::{Terminal, backend::TestBackend};

use super::*;
use crate::{screens::prompt_window::view_model::Counter, ui::tests::buffer_lines};

#[test]
fn the_count_is_on_the_right_and_the_cursor_after_the_text() {
    let vm = PromptVm {
        title: "Message".to_owned(),
        counter: Some(Counter {
            text: " 2 / 9 ".to_owned(),
            over: false,
        }),
        body: Body::Text {
            rows: vec![vec![("h".to_owned(), false), ("i".to_owned(), true)]],
            cursor: (2, 0),
        },
        extra_rows: 0,
    };
    let mut terminal = Terminal::new(TestBackend::new(30, 3)).unwrap();
    terminal
        .draw(|frame| draw(frame, frame.area(), &Theme::default(), &vm))
        .unwrap();
    let lines = buffer_lines(terminal.backend().buffer());
    assert!(lines[0].contains("Message"), "{lines:?}");
    assert!(lines[0].contains(" 2 / 9 "), "{lines:?}");
    assert!(lines[1].starts_with("│hi"), "{lines:?}");
    terminal
        .backend_mut()
        .assert_cursor_position(Position::new(3, 1));
    // `i` is selected, `h` isn't
    let buffer = terminal.backend().buffer();
    assert_ne!(buffer[(2, 1)].style(), buffer[(1, 1)].style());
}
