use ratatui::{Terminal, backend::TestBackend};

use super::*;
use crate::ui::tests::buffer_lines;

#[test]
fn a_long_message_wraps_and_the_popup_grows_to_fit() {
    let vm = ReportVm::Message {
        title: "Report chat".to_owned(),
        note: Note::Error("word ".repeat(20).trim_end().to_owned()),
    };
    let mut terminal = Terminal::new(TestBackend::new(60, 10)).unwrap();
    let mut drawn = None;
    terminal
        .draw(|frame| drawn = Some(draw(frame, frame.area(), &Theme::default(), &vm)))
        .unwrap();
    // 99 characters in 52 columns: two lines between the borders
    assert_eq!(drawn, Some((Rect::new(2, 3, 56, 4), 0)));
    let lines = buffer_lines(terminal.backend().buffer());
    assert!(lines[3].contains(" Report chat "), "{lines:?}");
    assert!(lines[4].starts_with("  │ word word"), "{lines:?}");
}
