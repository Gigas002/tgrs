use ratatui::{Terminal, backend::TestBackend};

use super::*;
use crate::{screens::reply_message::view_model::build, ui::tests::buffer_lines};

#[test]
fn the_text_is_framed_and_wrapped() {
    let mut terminal = Terminal::new(TestBackend::new(16, 4)).unwrap();
    terminal
        .draw(|frame| {
            draw(
                frame,
                frame.area(),
                &Theme::default(),
                &build("one two three"),
            );
        })
        .unwrap();
    let lines = buffer_lines(terminal.backend().buffer());
    assert!(lines[0].contains("Replying to"), "{lines:?}");
    assert_eq!(lines[1], "│↪ one two     │");
    assert_eq!(lines[2], "│three         │");
}
