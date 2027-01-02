use tgrs_app::session::{Action, Open};
use xilem::masonry::kurbo::{Point, Rect};

use crate::test_support::Window;

const SECTIONS: &str = r#"
[panels.info]
size = 344
profile = "sections"
rows = "plain"
ids = false
"#;

/// The left of the panel.
const LEFT: f64 = 1280.0 - 344.0;

/// The profile of the chat with this name.
fn profile_of(chat: &str) -> Window {
    let mut window = Window::with_chats();
    window.clicks(chat);
    let chat_id = window.state.session.open_chat_id();
    window.theme_is(SECTIONS);
    window.act(Action::Open(Open::Profile(chat_id)));
    window
}

/// The button that `text` is on.
fn button_of(window: &Window, text: &str) -> Rect {
    let at = in_panel(window, text).center();
    let mut buttons = window.buttons().into_iter();
    buttons.rfind(|button| button.contains(at)).unwrap()
}

/// Where the panel says `text`.
fn in_panel(window: &Window, text: &str) -> Rect {
    let texts = window.texts().into_iter();
    let mut texts = texts.filter(|(_, place)| place.x0 >= LEFT);
    let found = texts.find(|(says, _)| says == text);
    found
        .unwrap_or_else(|| panic!("no {text:?} in {:#?}", window.texts()))
        .1
}

#[test]
fn the_parts_of_a_profile_are_where_telegram_has_them() {
    let window = profile_of("Alice");
    let name = in_panel(&window, "Alice");
    assert!((name.center().x - (LEFT + 172.0)).abs() <= 1.0);
    assert_eq!((name.y0, name.height()), (113.0, 20.0));
    // Two buttons share the width
    let (first, second) = (button_of(&window, "Message"), button_of(&window, "Mute"));
    assert_eq!(first, Rect::new(LEFT + 18.0, 168.0, LEFT + 167.0, 220.0));
    assert_eq!(second, Rect::new(LEFT + 177.0, 168.0, LEFT + 326.0, 220.0));
    // What is known comes right under the cover
    let bio = in_panel(&window, "Bio");
    assert_eq!(
        (bio.x0, bio.y0),
        (LEFT + 23.0, 236.0 + 7.0 + 9.0 + 20.0 + 2.0)
    );
    // And after a divider what else there is to do
    let block = button_of(&window, "Block");
    assert_eq!(
        (block.x0, block.width(), block.height()),
        (LEFT, 344.0, 38.0)
    );
    assert_eq!(in_panel(&window, "Block").x0, LEFT + 79.0);
}

#[test]
fn the_members_are_under_how_many_there_are() {
    let window = profile_of("Linebender");
    let head = in_panel(&window, "3 MEMBERS");
    let member = in_panel(&window, "Ferris");
    assert_eq!((head.x0, member.x0), (LEFT + 79.0, LEFT + 79.0));
    assert_eq!(member.y0 - head.y0, 56.0 - 17.0 + 11.0);
}

#[test]
fn a_profile_does_what_its_buttons_say() {
    let mut window = profile_of("Alice");
    window.has_no_backend();
    window.asked();
    window.clicks_at(button_of(&window, "Mute").center());
    let asked = format!("{:?}", window.asked());
    assert!(asked.contains("ToggleMute"), "{asked}");
    // Its corner closes it
    window.clicks_at(Point::new(1280.0 - 8.0 - 20.0, 7.0 + 20.0));
    assert!(window.state.session.profile_page_vm().is_none());
    assert!(window.as_wide_as(344.0).is_none());
}

#[test]
fn a_profile_is_a_list_unless_the_theme_says_so() {
    let mut window = profile_of("Alice");
    window.theme_is("");
    assert!(window.state.session.profile_page_vm().is_none());
    assert!(window.place("Chat Info").is_some());
}
