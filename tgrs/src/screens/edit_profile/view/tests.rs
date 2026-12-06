use ratatui::{Terminal, backend::TestBackend};

use super::*;
use crate::{
    screens::edit_profile::view_model::Field,
    ui::{tests::buffer_lines, text_input::TextInput},
};

#[test]
fn labels_line_up_and_the_cursor_is_in_the_active_field() {
    let field = |label: &str, prefix: &str, text: &str, active| {
        let mut input = TextInput::default();
        input.set(text);
        Field {
            label: label.to_owned(),
            prefix: prefix.to_owned(),
            input,
            active,
        }
    };
    let vm = EditProfileVm {
        title: "Edit".to_owned(),
        fields: vec![
            field("Name", " ", "Ferris", false),
            field("Username", "@", "ferris", true),
        ],
        status: Note::Hint("keys".to_owned()),
        cursor: true,
    };
    let mut terminal = Terminal::new(TestBackend::new(64, 6)).unwrap();
    terminal
        .draw(|frame| {
            draw(frame, frame.area(), &Theme::default(), &vm);
        })
        .unwrap();
    let lines = buffer_lines(terminal.backend().buffer());
    assert_eq!(&lines[1][..lines[1].find('F').unwrap()], "│     Name   ");
    assert!(lines[2].starts_with("│ Username  @ferris"), "{lines:?}");
    assert!(lines[4].starts_with("│ keys"), "{lines:?}");
    // After the border, a padding column, the label, two spaces, `@` and the six letters
    terminal
        .backend_mut()
        .assert_cursor_position(Position::new(19, 2));
}
