use super::*;
use crate::app::test_support::DemoApp;
use crate::ui::tests::create_test_app_context;
use tgrs_tdlib::convert::OrderedChat;
use tgrs_tdlib::tdlib_rs::enums::ChatList;
use tgrs_tdlib::tdlib_rs::types::ChatPosition;

/// Puts the chats in the archive, the first on top.
fn archive(app_context: &AppContext, chat_ids: &[i64]) {
    let mut index = app_context.store().archive_index();
    for (order, chat_id) in chat_ids.iter().rev().enumerate() {
        index.insert(OrderedChat {
            chat_id: *chat_id,
            position: ChatPosition {
                list: ChatList::Archive,
                order: order as i64 + 1,
                is_pinned: false,
                source: None,
            },
        });
    }
}

fn create_test_archive_list() -> ArchiveListWindow {
    let app_context = create_test_app_context();
    archive(&app_context, &[10, 20, 30]);
    ArchiveListWindow::new(app_context)
}

fn selected_id(window: &ArchiveListWindow) -> Option<i64> {
    let index = window.chat_list_state.selected()?;
    window.visible_chats.get(index).map(|c| c.chat_id)
}

#[test]
fn rows_are_padded_like_their_left_and_bottom() {
    use ratatui::{Terminal, backend::TestBackend};
    let mut window = create_test_archive_list();
    let (width, height) = (30, 12);
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal
        .draw(|frame| window.draw(frame, frame.area()).unwrap())
        .unwrap();
    let rows: Vec<String> = terminal
        .backend()
        .buffer()
        .content()
        .chunks(usize::from(width))
        .map(|row| row.iter().map(|cell| cell.symbol()).collect())
        .collect();
    let screen = rows.join("\n");
    assert!(rows[0].contains("Archive"), "{screen}");
    // A blank row under the top border, then the selected chat
    assert_eq!(rows[1].trim_matches(['│', ' ']), "", "{screen}");
    assert!(rows[2].starts_with("│▸ "), "{screen}");
    // Its time column ends as far from the right border as the marker is from the left
    let area = window.last_list_area.unwrap();
    assert_eq!((area.x, area.y), (1, 2));
    assert_eq!(area.width, width - 2 - 2);
    // Clicks map to rows below the padding
    window.focus();
    let click = |row| crossterm::event::MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 3,
        row,
        modifiers: crossterm::event::KeyModifiers::NONE,
    };
    assert_eq!(window.handle_mouse_events(click(1)).unwrap(), None);
    assert_eq!(
        window.handle_mouse_events(click(5)).unwrap(),
        Some(Action::ArchiveListOpen)
    );
    assert_eq!(selected_id(&window), Some(20));
}

#[test]
fn moving_stops_at_the_ends_and_loads_more_chats() {
    let mut window = create_test_archive_list();
    window.update(Action::ArchiveListPrevious);
    assert_eq!(selected_id(&window), Some(10));
    for _ in 0..5 {
        window.update(Action::ArchiveListNext);
    }
    assert_eq!(selected_id(&window), Some(30));
    let effects = window.app_context.take_effects();
    assert!(effects.iter().any(|fx| {
        fx.commands
            .contains(&tgrs_app::bridge::BackendCommand::LoadMoreChats(true))
    }));
}

#[test]
fn opening_a_chat_keeps_the_archive_shown() {
    let mut app = DemoApp::new();
    app.press("space 3 right enter");
    assert_eq!(app.focused(), Some(ComponentName::Prompt));
    app.shows(&["┌ Archive ", "Message Old Releases"]);
}
