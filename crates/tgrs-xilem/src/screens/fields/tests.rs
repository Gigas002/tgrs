use tgrs_app::bridge::AuthPrompt;
use xilem::masonry::core::keyboard::{Key, NamedKey};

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
fn what_to_type_is_as_large_as_what_is_typed() {
    let hint = "First name";
    let mut window = Window::signing_in(AuthPrompt::Registration);
    let place = window.place(hint).unwrap();
    let ends = |row: Vec<u8>| {
        let behind = row[row.len() - 1];
        row.iter().rposition(|pixel| *pixel != behind).unwrap()
    };
    let hinted = ends(window.row(place));
    window.act(Action::SetAuthInput(hint.into()));
    // The caret is before both then
    window.presses(Key::Named(NamedKey::Home));
    let typed = ends(window.row(place));
    assert!(hinted > 50 && hinted == typed, "{hinted} {typed}");
}
