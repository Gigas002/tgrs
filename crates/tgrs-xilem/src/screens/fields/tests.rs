use tgrs_app::session::Open;

use super::*;
use crate::test_support::Window;

#[test]
fn the_caret_is_behind_what_was_typed() {
    assert_eq!(caret_in("555", "5555"), 4);
    assert_eq!(caret_in("555 1234", "555 91234"), 5);
    assert_eq!(caret_in("555 1234", "555 134"), 5);
    assert_eq!(caret_in("abcd", "axd"), 2);
    assert_eq!(caret_in("日本", "日x本"), 4);
    assert_eq!(caret_in("same", ""), 0);
}

/// Regression: what to type was written in Masonry's own font, larger than what is typed.
#[test]
fn what_to_type_is_as_high_as_what_is_typed() {
    let mut window = Window::with_chats();
    window.clicks("Alice");
    window.act(Action::Open(Open::SearchMessages));
    let input = window.state.session.drawer_vm().unwrap().input.unwrap();
    let hint = window.place(input.placeholder).unwrap();
    window.act(Action::SetOverlayInput("typed".into()));
    let typed = window.place("typed").unwrap();
    assert_eq!((hint.y0, hint.height()), (typed.y0, typed.height()));
}
