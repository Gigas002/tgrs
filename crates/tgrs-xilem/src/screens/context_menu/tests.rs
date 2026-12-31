use tgrs_app::bridge::BackendCommand;
#[cfg(feature = "timed-ttl")]
use xilem::masonry::core::keyboard::{Key, NamedKey};
use xilem::masonry::kurbo::Point;

use crate::test_support::Window;

/// The muting is in a menu of its own.
const TOGETHER: &str = "[menus]\nmute = \"together\"";

#[cfg(feature = "timed-ttl")]
fn press(window: &mut Window, keys: &[NamedKey]) {
    for key in keys {
        window.presses(Key::Named(*key));
    }
}

/// The window with the menu of the first chat, which somebody writes to.
fn with_menu() -> Window {
    let mut window = Window::with_chats();
    window.theme_is(TOGETHER);
    window.clicks("Alice");
    window.clicks("Write a message");
    window.asks_for_menu_of("Alice");
    window
}

#[test]
fn a_menu_opens_at_the_pointer() {
    let mut window = Window::with_chats();
    let chat = window.place("Alice").unwrap().center();
    window.asks_for_menu_of("Alice");
    let entry = window.place("View profile").unwrap();
    let near = |at: f64, corner: f64| (corner..corner + 60.0).contains(&at);
    assert!(near(entry.x0, chat.x) && near(entry.y0, chat.y), "{entry}");
}

#[test]
fn the_menu_of_a_button_opens_under_it() {
    let mut window = Window::with_chats();
    window.clicks("Alice");
    let header = window.place("Online").unwrap();
    let buttons = window.buttons().into_iter();
    let last = buttons
        .filter(|button| button.y1 < header.y1 + 20.0)
        .max_by(|a, b| a.x1.total_cmp(&b.x1))
        .unwrap();
    window.clicks_at(last.center());
    let entry = window.place("View profile").unwrap();
    assert!(entry.y0 > last.y1 && entry.y0 < last.y1 + 30.0, "{entry}");
    assert!(entry.x1 < 1280.0);
}

#[test]
fn a_press_beside_a_menu_closes_it() {
    let mut window = with_menu();
    window.clicks_at(Point::new(1000.0, 400.0));
    assert!(window.state.session.menu.is_none());
    assert!(window.place("View profile").is_none());
}

/// The numbers are those of Telegram Desktop's `reactStrip…`.
#[test]
fn the_reactions_are_in_a_strip_over_the_menu_of_a_message() {
    let mut window = Window::with_chats();
    window.theme_is("base = 'tdesktop'");
    window.clicks("Alice");
    let opens = |window: &mut Window| {
        window.asks_for_menu_of("ok");
        let [first, second] = ["👍", "👎"].map(|emoji| window.place(emoji).unwrap().center());
        assert_eq!(second.x - first.x, 32.0);
        (first, window.place("Reply").unwrap())
    };
    let (first, reply) = opens(&mut window);
    // The middle of the strip is 29 over the menu, whose first entry is 5 lower
    assert!((reply.center().y - first.y - (29.0 + 5.0 + 17.0)).abs() < 1.0);
    window.has_no_backend();
    window.clicks_at(first);
    let asked = window.asked();
    let reacts = |command: &BackendCommand| matches!(command, BackendCommand::SetReaction { emoji, .. } if emoji == "👍");
    assert!(asked.iter().any(reacts), "{asked:?}");
    // The arrow is after the last of the seven
    let (first, _) = opens(&mut window);
    window.clicks_at(first + (7.0 * 32.0, 0.0));
    let asked = window.asked();
    let more = |command: &BackendCommand| matches!(command, BackendCommand::LoadReactions { .. });
    assert!(asked.iter().any(more), "{asked:?}");
}

#[cfg(feature = "timed-ttl")]
#[test]
fn the_pointer_opens_the_menu_of_an_entry() {
    let mut window = with_menu();
    assert!(window.place("1 hour").is_none());
    let entry = window.place("Mute notifications").unwrap();
    window.points_at(entry.center());
    let beside = window.place("1 hour").unwrap();
    assert!(beside.x0 > entry.x1, "{beside} {entry}");
    window.has_no_backend();
    window.clicks("1 hour");
    let asked = window.asked();
    let muted = |command: &BackendCommand| {
        matches!(
            command,
            BackendCommand::MuteChatFor {
                duration_secs: 3600,
                ..
            }
        )
    };
    assert!(asked.iter().any(muted), "{asked:?}");
    assert!(window.state.session.menu.is_none());
}

#[cfg(feature = "timed-ttl")]
#[test]
fn the_keys_go_through_a_menu_and_that_beside_it() {
    let mut window = with_menu();
    let (down, right) = (NamedKey::ArrowDown, NamedKey::ArrowRight);
    press(&mut window, &[down, down, down, right]);
    assert!(window.place("1 hour").is_some());
    // The menu beside closes first
    window.escapes();
    assert!(window.place("1 hour").is_none());
    assert!(window.state.session.menu.is_some());
    window.escapes();
    assert!(window.state.session.menu.is_none());
}

#[test]
fn who_writes_goes_on_writing_after_a_menu() {
    let mut window = with_menu();
    window.types("no");
    window.escapes();
    window.types("yes");
    assert_eq!(window.state.session.composer.text, "yes");
}

#[test]
fn an_entry_that_destroys_asks_once_more() {
    let mut window = with_menu();
    window.has_no_backend();
    window.clicks("Delete chat");
    assert!(window.asked().is_empty());
    assert!(window.state.session.menu.is_some());
    window.clicks("delete chat");
    assert!(!window.asked().is_empty());
}

#[test]
fn a_line_parts_the_entries_of_a_menu() {
    let far = |list: &str| {
        let mut window = Window::with_chats();
        window.theme_is(&format!("base = 'tdesktop'\nmenus.message = {list}"));
        window.clicks("Alice");
        window.asks_for_menu_of("ok");
        assert!(window.place("Copy Text").is_none());
        window.place("Select").unwrap().y0 - window.place("Reply").unwrap().y0
    };
    // expandedMenuSeparator
    let line = far("['reply', 'line', 'select']") - far("['reply', 'select']");
    assert!((line - 14.0).abs() < 0.01, "{line}");
}
