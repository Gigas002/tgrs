use tgrs_app::session::{Action, Open};
use xilem::masonry::kurbo::Point;

use super::WIDTH;
use crate::test_support::Window;

/// The middle of the button that opens it.
const BUTTON: Point = Point::new(1177.0, 775.0);

/// The window with an open chat.
fn chat() -> Window {
    let mut window = Window::with_chats();
    window.clicks("Alice");
    window
}

#[test]
fn the_emoji_are_over_their_button() {
    let mut window = chat();
    window.clicks_at(BUTTON);
    let shown = window.as_wide_as(WIDTH).unwrap();
    assert!((BUTTON.y - 40.0..BUTTON.y - 10.0).contains(&shown.y1));
    assert!((BUTTON.x + 5.0..BUTTON.x + 25.0).contains(&shown.x1));
    // The button closes them too
    window.clicks_at(BUTTON);
    assert!(window.as_wide_as(WIDTH).is_none());
}

#[test]
fn an_emoji_goes_into_the_text() {
    let mut window = chat();
    window.clicks_at(BUTTON);
    window.clicks("Emoji");
    window.clicks("😎");
    assert_eq!(window.state.session.composer.text, "😎");
    // More can follow, by the keys as well
    window.types("a");
    assert_eq!(window.state.session.composer.text, "😎a");
    window.clicks_at(Point::new(700.0, 200.0));
    assert!(window.as_wide_as(WIDTH).is_none());
}

#[test]
fn the_emoji_leave_the_profile_where_it_is() {
    let mut window = chat();
    let chat = window.state.session.open_chat_id();
    window.act(Action::Open(Open::Profile(chat)));
    let page = window.texts().len();
    window.act(Action::TogglePicker);
    assert!(window.as_wide_as(WIDTH).is_some());
    assert!(window.texts().len() > page);
}
