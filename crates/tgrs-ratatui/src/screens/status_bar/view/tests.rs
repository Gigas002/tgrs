use ratatui::{Terminal, backend::TestBackend};

use super::*;
use crate::{screens::status_bar::view_model::Hint, ui::tests::buffer_lines};

fn line(vm: &StatusBarVm) -> String {
    let mut terminal = Terminal::new(TestBackend::new(40, 1)).unwrap();
    terminal
        .draw(|frame| draw(frame, frame.area(), &Theme::default(), vm))
        .unwrap();
    buffer_lines(terminal.backend().buffer()).remove(0)
}

#[test]
fn hints_are_apart_by_dots() {
    let hint = |key: &str, label: &str| Hint {
        key: key.to_owned(),
        label: label.to_owned(),
    };
    assert_eq!(
        line(&StatusBarVm::Hints(vec![
            hint("a", "one"),
            hint("b", "two")
        ])),
        " a one · b two"
    );
}

#[test]
fn a_message_is_shown_alone() {
    assert_eq!(line(&StatusBarVm::Message("Sent".to_owned())), " Sent");
}
