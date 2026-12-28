use tgrs_app::bridge::BackendEvent;

use super::*;
use crate::{app::test_support::DemoApp, settings::Settings};

const BARS: &str = "
[buttons.archive]
text = 'Old ones'
action = 'toggle_archive'
[buttons.find]
text = 'Find'
action = 'focus_search'
[buttons.search]
text = 'In chat'
[buttons.menu]
text = 'More'
[buttons.main_menu]
text = 'Main'
[ui.title_bar]
left = ['chat', 'search', 'menu']
right = ['unread', 'archive']
[ui.status_bar]
left = ['main_menu', 'find', 'folder']
right = ['account']";

fn app() -> DemoApp {
    let mut app = DemoApp::with_settings(&Settings::with_theme(BARS));
    // An unused key, for the message of the demo to go
    app.press("f5");
    app
}

#[test]
fn the_bars_have_what_the_theme_lists() {
    let mut app = app();
    app.open("Alice");
    app.backend_says(BackendEvent::UnreadCount(3));
    let screen = app.screen();
    let first = screen.lines().next().unwrap();
    let last = screen.lines().last().unwrap();
    for text in ["Alice", "In chat", "More", "3 unread messages", "Old ones"] {
        assert!(first.contains(text), "{text}:\n{first}");
    }
    assert!(!screen.contains("tgrs - v"), "{screen}");
    assert!(last.starts_with(" Main  Find  All "), "{last}");
    assert!(last.ends_with("Ferris"), "{last}");
}

#[test]
fn a_click_on_a_button_does_what_it_is_for() {
    let mut app = app();
    app.click("Old ones");
    app.shows(&["Archive"]);
    app.click("Find");
    assert!(app.context.is_typing());
    app.press("esc");

    app.open("Alice");
    app.click("In chat");
    assert_eq!(app.focused(), Some(ComponentName::SearchOverlay));
    app.press("esc");
    app.click("More");
    assert_eq!(app.focused(), Some(ComponentName::ChatActions));
    app.press("esc");
    let before = app.screen();
    app.click("Main");
    assert_eq!(app.focused(), Some(ComponentName::LeaderMenu));
    // A popup keeps the mouse: the click only closes it
    app.click("Old ones");
    assert_eq!(app.screen(), before);
}

#[test]
fn a_message_takes_the_place_of_the_status_bar() {
    let mut app = app();
    app.send(Action::StatusMessage("Copied".into()));
    app.shows(&["Copied"]);
    app.hides("Find");
}
