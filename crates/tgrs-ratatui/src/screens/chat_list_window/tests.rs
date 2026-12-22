use super::*;
use crate::{
    app::{
        action::{Action, Modifiers},
        test_support::DemoApp,
    },
    ui::tests::{create_mock_chat, create_test_app_context},
};
use crossterm::event::{KeyCode, KeyModifiers};
use tgrs_app::bridge::BackendCommand;

fn create_test_chat_list_window() -> ChatListWindow {
    let app_context = create_test_app_context();
    ChatListWindow::new(app_context)
}

fn setup_chats(window: &mut ChatListWindow, chat_names: &[&str]) {
    let mut chats = Vec::new();
    for (i, name) in chat_names.iter().enumerate() {
        chats.push(create_mock_chat(i as i64 + 1, name));
    }
    // Directly set the visible_chats (using internal access for testing)
    window.visible_chats = chats;
}

#[test]
fn test_chat_list_search_initial_state() {
    let window = create_test_chat_list_window();
    assert!(!window.search_mode, "Search mode should be false initially");
}

#[test]
fn test_chat_list_start_search() {
    let mut window = create_test_chat_list_window();
    window.update(Action::ChatListSearch);
    assert!(
        window.search_mode,
        "Search mode should be true after ChatListSearch"
    );
}

#[test]
fn test_chat_list_stop_search() {
    let mut window = create_test_chat_list_window();
    window.update(Action::ChatListSearch);
    assert!(window.search_mode);

    window.update(Action::ChatListUnselect);
    assert!(
        !window.search_mode,
        "Search mode should be false after Esc/Unselect"
    );
}

#[test]
fn test_chat_list_search_backspace() {
    let mut window = create_test_chat_list_window();
    window.update(Action::ChatListSearch);

    let modifiers = Modifiers::from(KeyModifiers::empty());
    window.update(Action::Key(KeyCode::Char('a'), modifiers.clone()));
    window.update(Action::Key(KeyCode::Char('b'), modifiers.clone()));
    assert_eq!(window.search_input, "ab");

    window.update(Action::Key(KeyCode::Backspace, modifiers));
    assert_eq!(window.search_input, "a");
}

#[test]
fn test_chat_list_search_exit_with_enter() {
    let mut window = create_test_chat_list_window();
    window.update(Action::ChatListSearch);
    assert!(window.search_mode);

    let modifiers = Modifiers::from(KeyModifiers::empty());
    window.update(Action::Key(KeyCode::Enter, modifiers));
    assert!(!window.search_mode, "Search should exit with Enter");
}

#[test]
fn test_chat_list_search_exit_with_esc() {
    let mut window = create_test_chat_list_window();
    window.update(Action::ChatListSearch);
    assert!(window.search_mode);

    window.update(Action::ChatListUnselect);
    assert!(!window.search_mode, "Search should exit with Esc/Unselect");
}

#[test]
fn test_chat_list_search_clear_on_exit() {
    let mut window = create_test_chat_list_window();
    window.update(Action::ChatListSearch);

    let modifiers = Modifiers::from(KeyModifiers::empty());
    window.update(Action::Key(KeyCode::Char('t'), modifiers.clone()));
    window.update(Action::Key(KeyCode::Char('e'), modifiers.clone()));
    window.update(Action::Key(KeyCode::Char('s'), modifiers.clone()));
    window.update(Action::Key(KeyCode::Char('t'), modifiers));
    assert_eq!(window.search_input, "test");

    window.update(Action::ChatListUnselect);
    assert!(
        window.search_input.is_empty(),
        "Search input should be cleared on exit"
    );
}

#[test]
fn test_chat_list_left_click_when_not_focused_returns_none() {
    use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
    use ratatui::layout::Rect;

    let mut window = create_test_chat_list_window();
    setup_chats(&mut window, &["Alice", "Bob"]);
    window.focused = false;
    window.last_list_area = Some(Rect::new(0, 0, 20, 10));

    let mouse = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 5,
        row: 2,
        modifiers: crossterm::event::KeyModifiers::empty(),
    };
    let result = window.handle_mouse_events(mouse).unwrap();

    assert_eq!(
        result, None,
        "Left click on chat list when not focused should not open a chat (focus first)"
    );
}

#[test]
fn test_chat_list_left_click_on_item_when_focused_selects_and_returns_open() {
    use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
    use ratatui::layout::Rect;

    let mut window = create_test_chat_list_window();
    setup_chats(&mut window, &["Alice", "Bob", "Charlie"]);
    window.focused = true;
    // Rows start below the top border and padding at row 2, 3 rows each: Bob at rows 5-7.
    window.last_list_area = Some(Rect::new(1, 2, 16, 7));
    window.chat_list_state.select(Some(0));

    let mouse = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 5,
        row: 5, // first row of index 1 (Bob)
        modifiers: crossterm::event::KeyModifiers::empty(),
    };
    let result = window.handle_mouse_events(mouse).unwrap();

    assert_eq!(
        result,
        Some(Action::ChatListOpen),
        "Left click on item when focused should open that chat (as with Enter)"
    );
    assert_eq!(
        window.chat_list_state.selected(),
        Some(1),
        "Clicked row (index 1) should be selected"
    );
}

#[test]
fn the_archive_row_comes_first_and_opens_the_archived_chats() {
    let mut app = DemoApp::new();
    app.shows(&["Archived cha"]);
    app.press("up up up up enter");
    assert_eq!(app.focused(), Some(ComponentName::ArchiveList));
    app.shows(&["Old Rel"]);
    assert!(app.sent().is_empty());
}

#[test]
fn chat_keys_act_on_the_selected_chat_but_not_the_archive_row() {
    let mut app = DemoApp::new();
    app.press("up up up up");
    for key in ["a", "m", "p"] {
        app.press(key);
        assert!(app.sent().is_empty(), "{key}");
        assert_eq!(app.focused(), Some(ComponentName::ChatList), "{key}");
    }
    app.press("down down m");
    let sent = app.sent();
    assert!(
        matches!(sent.last(), Some(BackendCommand::Chat { .. })),
        "{sent:?}"
    );
    app.press("a");
    app.shows(&["┌ Linebender & GPUI "]);
}

#[test]
fn brackets_go_through_the_folders() {
    let mut app = DemoApp::new();
    app.press("]");
    app.shows(&["Chats [Unread]"]);
    app.press("]");
    app.shows(&["Chats [Personal]", "Alice"]);
    app.hides("Linebender");
    app.press("[ [ [");
    app.shows(&["Chats [Archive]", "Old Rel"]);
}

#[test]
fn enter_opens_the_chat_found_and_ends_the_search() {
    let mut app = DemoApp::new();
    app.send(Action::ChatListSearch);
    app.type_text("desi");
    app.hides("Linebender");
    app.press("enter");
    assert!(!app.context.is_typing());
    assert!(
        app.sent()
            .iter()
            .any(|c| matches!(c, BackendCommand::OpenChat(_)))
    );
    app.shows(&["Message UI Design Notes", "Linebender"]);
}
