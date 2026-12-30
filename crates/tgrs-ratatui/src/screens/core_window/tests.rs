use super::*;
use crate::{
    app::{action::Action, event::Event, test_support::DemoApp},
    ui::tests::create_test_app_context,
};

fn create_test_core_window() -> CoreWindow {
    let app_context = create_test_app_context();
    CoreWindow::new(app_context)
}

#[test]
fn test_alt_r_activates_chat_list_search_when_nothing_focused() {
    let mut window = create_test_core_window();
    window.component_focused = None;

    // Simulate Alt+R keypress (this would come from keymap, but we test the action directly)
    window.update(Action::ChatListSearch);

    // Should focus ChatList and activate search
    assert_eq!(
        window.component_focused,
        Some(ComponentName::ChatList),
        "ChatList should be focused after Alt+R when nothing is focused"
    );
}

#[test]
fn test_alt_r_activates_chat_list_search_when_chat_list_focused() {
    let mut window = create_test_core_window();
    window.component_focused = Some(ComponentName::ChatList);
    if let Some(component) = window.components.get_mut(&ComponentName::ChatList) {
        component.focus();
    }

    window.update(Action::ChatListSearch);

    assert_eq!(
        window.component_focused,
        Some(ComponentName::ChatList),
        "ChatList should remain focused"
    );
}

#[test]
fn test_mouse_click_in_chat_list_when_not_focused_focuses_and_opens() {
    use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
    use ratatui::layout::Rect;

    let mut window = create_test_core_window();
    window.component_focused = Some(ComponentName::Chat);

    // Set ChatList area so click is inside it
    let chat_list_rect = Rect::new(0, 0, 20, 10);
    window
        .last_focusable_areas
        .insert(ComponentName::ChatList, chat_list_rect);

    let mouse = MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: 5,
        row: 5,
        modifiers: crossterm::event::KeyModifiers::empty(),
    };
    let result = window.handle_events(Some(Event::Mouse(mouse)));

    // The click focuses the chat list, then the list takes it; with no chats
    // drawn there's nothing under it to open
    assert_eq!(window.component_focused, Some(ComponentName::ChatList));
    assert_eq!(
        window.app_context.focused_component(),
        Some(ComponentName::ChatList)
    );
    assert_eq!(result.unwrap(), None);
}

#[test]
fn test_popup_to_popup_focus_hides_previous() {
    let mut window = create_test_core_window();

    // Show and focus command guide
    window.update(Action::ShowCommandGuide);
    assert!(
        window.is_popup_visible(ComponentName::CommandGuide),
        "Command guide should be visible"
    );

    // Manually show upload explorer and focus it (simulating direct focus)
    window.active_popup = Some(ComponentName::FileUploadExplorer);
    window.update(Action::FocusComponent(ComponentName::FileUploadExplorer));

    // Command guide should be hidden because we focused away from it (popup to popup)
    assert!(
        !window.is_popup_visible(ComponentName::CommandGuide),
        "Command guide should be hidden when focusing upload explorer"
    );
    assert_eq!(
        window.component_focused,
        Some(ComponentName::FileUploadExplorer),
        "Upload explorer should be focused"
    );
}

#[test]
fn test_focus_component_hides_previous_popup() {
    let mut window = create_test_core_window();

    // Show command guide
    window.update(Action::ShowCommandGuide);
    assert!(
        window.is_popup_visible(ComponentName::CommandGuide),
        "Command guide should be visible"
    );
    assert_eq!(
        window.component_focused,
        Some(ComponentName::CommandGuide),
        "Command guide should be focused"
    );

    // Focus ChatList - should hide command guide since it was a popup
    window.update(Action::FocusComponent(ComponentName::ChatList));
    assert!(
        !window.is_popup_visible(ComponentName::CommandGuide),
        "Command guide should be hidden when focusing another component"
    );
    assert_eq!(
        window.component_focused,
        Some(ComponentName::ChatList),
        "ChatList should be focused"
    );

    // Show upload explorer
    window.update(Action::ShowFileUploadExplorer);
    assert!(
        window.is_popup_visible(ComponentName::FileUploadExplorer),
        "Upload explorer should be visible"
    );

    // Focus Chat - should hide upload explorer
    window.update(Action::FocusComponent(ComponentName::Chat));
    assert!(
        !window.is_popup_visible(ComponentName::FileUploadExplorer),
        "Upload explorer should be hidden when focusing Chat"
    );
    assert_eq!(
        window.component_focused,
        Some(ComponentName::Chat),
        "Chat should be focused"
    );
}

#[test]
fn test_focus_non_popup_does_not_hide_non_popup() {
    let mut window = create_test_core_window();

    // Focus ChatList
    window.update(Action::FocusComponent(ComponentName::ChatList));
    assert_eq!(
        window.component_focused,
        Some(ComponentName::ChatList),
        "ChatList should be focused"
    );

    // Focus Chat - should not trigger any hiding since ChatList is not a popup
    window.update(Action::FocusComponent(ComponentName::Chat));
    assert_eq!(
        window.component_focused,
        Some(ComponentName::Chat),
        "Chat should be focused"
    );
    // No assertions about hiding because ChatList is not a popup component
}

#[test]
fn a_pane_is_focused_from_the_start() {
    let window = create_test_core_window();
    assert_eq!(window.component_focused, Some(ComponentName::ChatList));
    assert_eq!(
        window.app_context.focused_component(),
        Some(ComponentName::ChatList)
    );
}

#[test]
fn esc_never_leaves_nothing_focused() {
    let mut window = create_test_core_window();
    for pane in [
        ComponentName::ChatList,
        ComponentName::Chat,
        ComponentName::TopicList,
        ComponentName::ArchiveList,
    ] {
        window.focus_only(Some(pane));
        window.update(Action::UnfocusComponent);
        assert_eq!(window.component_focused, Some(pane), "esc in {pane}");
    }

    // Leaving the prompt goes back to the messages
    window.focus_only(Some(ComponentName::Prompt));
    window.update(Action::UnfocusComponent);
    assert_eq!(window.component_focused, Some(ComponentName::Chat));

    // A popup goes away and a pane gets the focus
    window.update(Action::ShowCommandGuide);
    window.update(Action::UnfocusComponent);
    assert_eq!(window.active_popup, None);
    assert!(
        window
            .component_focused
            .is_some_and(|focused| !focused.is_popup())
    );
}

#[test]
fn with_the_chat_list_hidden_the_chat_is_the_fallback() {
    let mut window = create_test_core_window();
    window.update(Action::ToggleChatList);
    window.update(Action::ShowCommandGuide);
    window.update(Action::HideCommandGuide);
    assert_eq!(window.component_focused, Some(ComponentName::Chat));
}

#[test]
fn command_guide_toggles() {
    let mut window = create_test_core_window();
    window.update(Action::ShowCommandGuide);
    assert!(window.is_popup_visible(ComponentName::CommandGuide));
    window.update(Action::ShowCommandGuide);
    assert_eq!(window.active_popup, None);
    assert_eq!(window.component_focused, Some(ComponentName::ChatList));
}

mod panes {
    use super::*;
    use crate::settings::ActionBinding;
    use crossterm::event::{KeyCode, KeyModifiers};

    fn focused(window: &CoreWindow) -> Option<ComponentName> {
        window.component_focused
    }

    #[test]
    fn left_and_right_move_between_panes_and_stop_at_the_ends() {
        let mut window = create_test_core_window();
        window.focus_only(Some(ComponentName::ChatList));
        window.update(Action::FocusPreviousPane);
        assert_eq!(focused(&window), Some(ComponentName::ChatList));
        window.update(Action::FocusNextPane);
        assert_eq!(focused(&window), Some(ComponentName::Chat));
        window.update(Action::FocusNextPane);
        assert_eq!(focused(&window), Some(ComponentName::Prompt));
        window.update(Action::FocusNextPane);
        assert_eq!(focused(&window), Some(ComponentName::Prompt));
        // Esc in the prompt goes back to the messages
        window.update(Action::UnfocusComponent);
        assert_eq!(focused(&window), Some(ComponentName::Chat));
    }

    #[test]
    fn a_hidden_chat_list_is_skipped() {
        let mut window = create_test_core_window();
        window.toggle_chat_list();
        window.focus_only(Some(ComponentName::Chat));
        window.update(Action::FocusPreviousPane);
        assert_eq!(focused(&window), Some(ComponentName::Chat));
    }

    #[test]
    fn alt_arrows_resize_the_focused_pane() {
        let mut window = create_test_core_window();
        let start = window.size_chat_list;
        window.focus_only(Some(ComponentName::ChatList));
        window.update(Action::ResizePaneWider);
        assert_eq!(window.size_chat_list, start + 1);
        // The chat is on the other side: wider chat, narrower chat list
        window.focus_only(Some(ComponentName::Chat));
        window.update(Action::ResizePaneWider);
        window.update(Action::ResizePaneWider);
        assert_eq!(window.size_chat_list, start - 1);

        window.focus_only(Some(ComponentName::Prompt));
        window.update(Action::ResizePaneTaller);
        assert_eq!(window.prompt_extra_rows, 1);
        // A taller chat takes the row back, and the prompt never shrinks below its text
        window.focus_only(Some(ComponentName::Chat));
        window.update(Action::ResizePaneTaller);
        window.update(Action::ResizePaneTaller);
        assert_eq!(window.prompt_extra_rows, 0);
    }

    #[test]
    fn arrows_are_bound_like_concord() {
        let app_context = create_test_app_context();
        let keymap = app_context.keymap_config();
        let action = |component, code, modifiers| match keymap
            .get_map_of(Some(component))
            .get(&Event::Key(code, modifiers))
        {
            Some(ActionBinding::Single { action, .. }) => Some(action.clone()),
            _ => None,
        };
        let none = KeyModifiers::NONE;
        let alt = KeyModifiers::ALT;
        assert_eq!(
            action(ComponentName::ChatList, KeyCode::Right, none),
            Some(Action::FocusNextPane)
        );
        assert_eq!(
            action(ComponentName::Chat, KeyCode::Left, none),
            Some(Action::FocusPreviousPane)
        );
        assert_eq!(
            action(ComponentName::Chat, KeyCode::Char('i'), none),
            Some(Action::FocusComponent(ComponentName::Prompt))
        );
        // Plain arrows move the cursor in the prompt
        assert_eq!(action(ComponentName::Prompt, KeyCode::Left, none), None);
        for component in [
            ComponentName::ChatList,
            ComponentName::Chat,
            ComponentName::Prompt,
        ] {
            assert_eq!(
                action(component, KeyCode::Right, alt),
                Some(Action::ResizePaneWider)
            );
            assert_eq!(
                action(component, KeyCode::Up, alt),
                Some(Action::ResizePaneTaller)
            );
        }
    }
}

mod leader {
    use super::*;

    #[test]
    fn space_then_one_hides_the_chat_list_and_gives_the_focus_back() {
        let mut window = create_test_core_window();
        window.focus_only(Some(ComponentName::ChatList));
        window.update(Action::ShowLeaderMenu);
        assert_eq!(window.active_popup, Some(ComponentName::LeaderMenu));
        assert_eq!(window.component_focused, Some(ComponentName::LeaderMenu));
        // What the run loop sends for `1`
        window.update(Action::HideLeaderMenu);
        assert_eq!(window.component_focused, Some(ComponentName::ChatList));
        window.update(Action::ToggleChatList);
        assert_eq!(window.size_chat_list, 0);
        // The hidden chat list hands the focus to the chat
        assert_eq!(window.component_focused, Some(ComponentName::Chat));
        assert_eq!(window.active_popup, None);
        // And shows it again
        window.update(Action::ShowLeaderMenu);
        window.update(Action::HideLeaderMenu);
        window.update(Action::ToggleChatList);
        assert!(window.size_chat_list > 0);
    }
}

/// A core window whose open chat is a forum.
fn create_forum_core_window() -> CoreWindow {
    let window = create_test_core_window();
    window.app_context.store().set_open_chat_is_forum(true);
    window
}

#[test]
fn the_topic_list_is_a_pane_only_in_a_forum() {
    let mut window = create_test_core_window();
    assert!(!window.panes().contains(&ComponentName::TopicList));
    window.update(Action::FocusComponent(ComponentName::TopicList));
    assert_ne!(window.component_focused, Some(ComponentName::TopicList));

    let mut window = create_forum_core_window();
    assert_eq!(
        window.panes(),
        [
            ComponentName::ChatList,
            ComponentName::TopicList,
            ComponentName::Chat,
            ComponentName::Prompt
        ]
    );
    window.focus_only(Some(ComponentName::ChatList));
    window.update(Action::FocusNextPane);
    assert_eq!(window.component_focused, Some(ComponentName::TopicList));
    window.update(Action::FocusNextPane);
    assert_eq!(window.component_focused, Some(ComponentName::Chat));
}

#[test]
fn the_topic_list_can_be_hidden_and_shown_again() {
    let mut window = create_forum_core_window();
    window.focus_only(Some(ComponentName::TopicList));
    window.update(Action::ToggleTopicList);
    assert!(!window.topic_list_shown());
    assert_eq!(window.component_focused, Some(ComponentName::Chat));
    assert!(!window.panes().contains(&ComponentName::TopicList));

    // Focusing it shows it again
    window.update(Action::FocusComponent(ComponentName::TopicList));
    assert!(window.topic_list_shown());
    assert_eq!(window.component_focused, Some(ComponentName::TopicList));
}

#[test]
fn the_topic_list_resizes_and_leaves_room_for_the_chat() {
    let mut window = create_forum_core_window();
    window.focus_only(Some(ComponentName::TopicList));
    let start = window.size_topic_list;
    window.update(Action::ResizePaneWider);
    assert_eq!(window.size_topic_list, start + 1);
    // The chat grows by taking from the topic list, not the chat list
    window.focus_only(Some(ComponentName::Chat));
    let chat_list = window.size_chat_list;
    window.update(Action::ResizePaneWider);
    assert_eq!(window.size_topic_list, start);
    assert_eq!(window.size_chat_list, chat_list);

    window.focus_only(Some(ComponentName::TopicList));
    for _ in 0..100 {
        window.update(Action::ResizePaneWider);
    }
    for _ in 0..100 {
        window.update(Action::IncreaseChatListSize);
    }
    assert!(window.size_chat_list + window.size_topic_list <= MAX_SIDE_PANES_SIZE);
    for _ in 0..100 {
        window.update(Action::ResizePaneNarrower);
    }
    assert_eq!(window.size_topic_list, MIN_CHAT_LIST_SIZE);
}

#[test]
fn a_forum_draws_the_topics_between_the_chats_and_the_chat() {
    use ratatui::{Terminal, backend::TestBackend};
    let mut window = create_forum_core_window();
    let (width, height) = (100, 20);
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal
        .draw(|frame| window.draw(frame, frame.area()).unwrap())
        .unwrap();
    let top: String = terminal.backend().buffer().content()[..usize::from(width)]
        .iter()
        .map(|cell| cell.symbol())
        .collect();
    let chats = top.find("Chats").unwrap();
    let topics = top.find("Topics").expect(&top);
    let chat = top.find("Chat ").unwrap();
    assert!(chats < topics && topics < chat, "{top}");
}

#[test]
fn the_archive_is_a_pane_once_opened_and_closes_for_another_chat() {
    let mut window = create_forum_core_window();
    assert!(!window.panes().contains(&ComponentName::ArchiveList));

    window.update(Action::FocusComponent(ComponentName::ArchiveList));
    assert_eq!(window.component_focused, Some(ComponentName::ArchiveList));
    assert_eq!(
        window.panes(),
        [
            ComponentName::ChatList,
            ComponentName::ArchiveList,
            ComponentName::TopicList,
            ComponentName::Chat,
            ComponentName::Prompt
        ]
    );
    // The chat grows by taking from the pane next to it
    window.focus_only(Some(ComponentName::Chat));
    let (archive, topics) = (window.size_archive_list, window.size_topic_list);
    window.update(Action::ResizePaneWider);
    assert_eq!(window.size_topic_list, topics - 1);
    assert_eq!(window.size_archive_list, archive);

    window.focus_only(Some(ComponentName::ArchiveList));
    window.update(Action::CloseArchiveList);
    assert!(!window.panes().contains(&ComponentName::ArchiveList));
    assert_eq!(window.component_focused, Some(ComponentName::ChatList));
}

#[test]
fn the_archive_can_be_toggled() {
    let mut window = create_test_core_window();
    window.update(Action::ToggleArchiveList);
    assert!(window.panes().contains(&ComponentName::ArchiveList));
    window.update(Action::ToggleArchiveList);
    assert!(!window.panes().contains(&ComponentName::ArchiveList));
}

#[test]
fn wide_side_panes_are_narrowed_to_leave_room_for_the_chat() {
    use ratatui::{Terminal, backend::TestBackend};
    let mut window = create_test_core_window();
    window.update(Action::FocusComponent(ComponentName::ArchiveList));
    for _ in 0..100 {
        window.update(Action::IncreaseChatListSize);
    }
    window.focus_only(Some(ComponentName::ArchiveList));
    for _ in 0..100 {
        window.update(Action::ResizePaneWider);
    }
    assert!(window.side_panes_size() <= MAX_SIDE_PANES_SIZE);

    // A forum opens: its topics get room from the others
    window.app_context.store().set_open_chat_is_forum(true);
    let mut terminal = Terminal::new(TestBackend::new(100, 20)).unwrap();
    terminal
        .draw(|frame| window.draw(frame, frame.area()).unwrap())
        .unwrap();
    assert!(window.side_panes_size() <= MAX_SIDE_PANES_SIZE);
    assert!(window.size_chat_list >= MIN_CHAT_LIST_SIZE);
    assert!(window.size_archive_list >= MIN_CHAT_LIST_SIZE);
}

#[test]
fn closing_the_command_guide_gives_the_focus_back() {
    let mut window = create_test_core_window();
    window.focus_only(Some(ComponentName::Chat));
    window.update(Action::ShowCommandGuide);
    assert_eq!(window.component_focused, Some(ComponentName::CommandGuide));
    window.update(Action::HideCommandGuide);
    assert_eq!(window.component_focused, Some(ComponentName::Chat));

    // Opened from the leader menu: back where the menu was opened
    window.focus_only(Some(ComponentName::Prompt));
    window.update(Action::ShowLeaderMenu);
    window.update(Action::ShowCommandGuide);
    window.update(Action::HideLeaderMenu);
    window.update(Action::HideCommandGuide);
    assert_eq!(window.component_focused, Some(ComponentName::Prompt));
}

/// Every popup, opened from the messages of a chat, gives the focus back when it closes.
#[test]
fn popups_give_the_focus_back() {
    for (keys, popup) in [
        ("enter", ComponentName::MessageActions),
        ("alt+r", ComponentName::SearchOverlay),
        ("f", ComponentName::Forward),
        ("space c", ComponentName::ChatActions),
        ("space g", ComponentName::SearchOverlay),
        ("space i", ComponentName::Profile),
        ("space m", ComponentName::Profile),
        ("space e", ComponentName::EditProfile),
        ("space n", ComponentName::FindChat),
        ("space d", ComponentName::Sessions),
        ("space b", ComponentName::BlockedList),
        ("space t", ComponentName::Downloads),
        ("space S", ComponentName::Storage),
        ("space N", ComponentName::NotificationSettings),
        ("space P", ComponentName::Privacy),
        ("space s", ComponentName::StickerPicker),
        ("alt+f1", ComponentName::CommandGuide),
        ("space", ComponentName::LeaderMenu),
    ] {
        let mut app = DemoApp::in_chat("Alice");
        app.press(keys);
        assert_eq!(app.focused(), Some(popup), "{keys}:\n{}", app.screen());
        app.press("esc");
        assert_eq!(app.focused(), Some(ComponentName::Chat), "{keys}");
    }
}

#[test]
fn a_popup_takes_the_place_of_another() {
    let mut app = DemoApp::in_chat("Alice");
    // Without a file dialog on the desktop the explorer opens
    app.press("alt+f1");
    app.backend_says(tgrs_app::bridge::BackendEvent::NoFileDialog);
    assert_eq!(app.focused(), Some(ComponentName::FileUploadExplorer));
    // One of the session's
    app.act(SessionAction::Open(Open::Downloads));
    assert_eq!(app.focused(), Some(ComponentName::Downloads));
    app.shows(&["No downloads yet"]);
    // And back: the session's is closed with it
    app.send(Action::ShowCommandGuide);
    assert_eq!(app.focused(), Some(ComponentName::CommandGuide));
    app.hides("No downloads yet");
    app.press("esc");
    assert_eq!(app.focused(), Some(ComponentName::Chat));
}

#[test]
fn searching_the_chats_closes_the_message_search() {
    let mut app = DemoApp::in_chat("Alice");
    app.act(SessionAction::Open(Open::SearchMessages));
    assert_eq!(app.focused(), Some(ComponentName::SearchOverlay));
    app.send(Action::ChatListSearch);
    assert_eq!(app.focused(), Some(ComponentName::ChatList));
    assert!(app.context.is_typing());
    app.hides("Search messages");
}

#[test]
fn what_needs_an_open_chat_says_so() {
    let mut app = DemoApp::new();
    app.context.store().set_open_chat_id_i64(0);
    app.press("alt+2");
    for keys in ["space c", "space i", "space s"] {
        app.press(keys);
        assert_eq!(app.focused(), Some(ComponentName::Chat), "{keys}");
        app.shows(&["Open a chat "]);
    }
}

#[test]
fn a_chat_key_that_leaves_asks_first() {
    let mut app = DemoApp::in_chat("Linebender");
    app.send(Action::SelectedChat(tgrs_core::model::ChatCommand::Remove));
    assert_eq!(app.focused(), Some(ComponentName::ChatActions));
    app.shows(&["▸ D Once more to confirm: leave group"]);
    assert!(app.sent().is_empty());
    app.press("enter");
    assert_eq!(app.sent().len(), 1);
    assert_eq!(app.focused(), Some(ComponentName::Chat));
}

#[test]
fn opening_a_chat_moves_to_the_prompt_and_a_forum_to_its_topics() {
    let mut app = DemoApp::new();
    app.click("Linebender");
    assert_eq!(app.focused(), Some(ComponentName::TopicList));
    app.click("Alice");
    assert_eq!(app.focused(), Some(ComponentName::Prompt));
    // Clicking a pane focuses it
    app.click("Hey! Testing");
    assert_eq!(app.focused(), Some(ComponentName::Chat));
}

#[test]
fn the_reply_line_names_the_message_until_it_is_cancelled() {
    let mut app = DemoApp::in_chat("Alice");
    app.press("up R");
    app.shows(&["Replying to"]);
    app.type_text("kept");
    app.press("esc");
    app.hides("Replying to");
    assert_eq!(app.context.session().composer.text, "kept");
}

#[test]
fn leaving_the_prompt_saves_the_draft() {
    let mut app = DemoApp::in_chat("Alice");
    app.press("i");
    app.type_text("later");
    app.press("esc");
    assert_eq!(app.focused(), Some(ComponentName::Chat));
    assert!(matches!(
        app.sent().last(),
        Some(tgrs_app::bridge::BackendCommand::SaveDraft { text, .. }) if text == "later"
    ));
}

#[test]
fn multiple_key_binding_does_not_panic_in_handle_events() {
    use crate::config::{KeymapFile, keymap as keymap_file};
    use crate::settings::{Keymap, Settings};
    use crossterm::event::{KeyCode, KeyModifiers};
    use tgrs_client::store::Store;

    let mut settings = Settings::for_tests();
    let user: KeymapFile = toml::from_str(
        r#"
        [chat]
        keymap = [{ keys = ["w", "w"], command = "quit" }]
        "#,
    )
    .unwrap();
    settings.keymap = Keymap::resolve(&keymap_file::bundled(), Some(&user)).unwrap();
    let ctx = Arc::new(AppContext::new(&settings, Arc::new(Store::default())));
    let mut window = CoreWindow::new(ctx);
    window.focus_only(Some(ComponentName::Chat));

    let res = window.handle_events(Some(Event::Key(KeyCode::Char('w'), KeyModifiers::NONE)));
    assert_eq!(res.unwrap(), Some(Action::Unknown));
}
