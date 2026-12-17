use ratatui::{Terminal, backend::TestBackend};
use tgrs_core::model::{MessageEntry, TdMessageSender};

use super::*;
use crate::ui::tests::{buffer_lines, create_test_app_context};

#[test]
fn the_heading_the_message_and_the_keys_stack_up() {
    let app_context = create_test_app_context();
    let entry = MessageEntry::plain(1, TdMessageSender::User(2), "pinned text", 0);
    let vm = PinnedVm {
        title: "1/1".to_owned(),
        heading: "Pinned:".to_owned(),
        message: message::full_props(&entry, false, &app_context, true),
        hint: "keys".to_owned(),
    };
    let mut terminal = Terminal::new(TestBackend::new(40, 12)).unwrap();
    let mut popup = Rect::default();
    terminal
        .draw(|frame| popup = draw(frame, frame.area(), &Theme::default(), &vm))
        .unwrap();
    let lines = buffer_lines(terminal.backend().buffer());
    let row = |y: u16| lines[usize::from(y)].clone();
    assert!(row(popup.y).contains("1/1"), "{lines:?}");
    assert!(row(popup.y + 1).contains("Pinned:"), "{lines:?}");
    assert!(row(popup.y + 3).contains("pinned text"), "{lines:?}");
    assert!(row(popup.bottom() - 3).contains("keys"), "{lines:?}");
}
