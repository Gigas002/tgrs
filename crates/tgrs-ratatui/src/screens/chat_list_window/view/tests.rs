use ratatui::{Terminal, backend::TestBackend};

use super::*;
use crate::{
    screens::chat_list_window::view_model::SearchVm, ui::tests::buffer_lines,
    widgets::list_row::PaneProps,
};

#[test]
fn the_search_bar_sits_over_the_list_with_the_cursor_after_the_text() {
    let vm = ChatListVm {
        search: Some(SearchVm {
            title: "Search chats".to_owned(),
            text: "ru_".to_owned(),
            cursor: 2,
        }),
        list: PaneProps {
            title: "Chats".to_owned(),
            focused: true,
            empty: None,
            rows: vec![],
        },
    };
    let mut terminal = Terminal::new(TestBackend::new(30, 8)).unwrap();
    let mut rows = None;
    terminal
        .draw(|frame| {
            rows = Some(draw(
                frame,
                frame.area(),
                &Theme::default(),
                &vm,
                &mut ListState::default(),
            ));
        })
        .unwrap();
    let lines = buffer_lines(terminal.backend().buffer());
    assert!(lines[0].contains("Search chats"), "{lines:?}");
    assert!(lines[1].starts_with("│ru_"), "{lines:?}");
    assert!(lines[3].contains("Chats"), "{lines:?}");
    terminal
        .backend_mut()
        .assert_cursor_position(Position::new(3, 1));
    assert_eq!(
        rows,
        Some(rows_area(Rect::new(0, 0, 30, 8), &Theme::default(), true))
    );
}
