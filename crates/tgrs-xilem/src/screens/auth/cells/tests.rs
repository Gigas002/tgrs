use tgrs_app::bridge::{AuthAnswer, AuthPrompt, BackendCommand, BackendEvent};
use tgrs_client::{CodeSent, LoginDetails};

use super::*;
use crate::test_support::Window;

#[test]
fn keys_mean_something_in_cells() {
    assert_eq!(
        cell_key(&Key::Character("1".into())),
        Some(CellKey::Text("1"))
    );
    for (key, means) in [
        (NamedKey::ArrowRight, Some(CellKey::Next)),
        (NamedKey::ArrowUp, Some(CellKey::Before)),
        (NamedKey::Home, Some(CellKey::First)),
        (NamedKey::PageDown, Some(CellKey::Last)),
        (NamedKey::Delete, Some(CellKey::Delete)),
        (NamedKey::Backspace, Some(CellKey::Backspace)),
        (NamedKey::Shift, None),
    ] {
        assert_eq!(cell_key(&Key::Named(key)), means);
    }
}

/// The window with five cells for a code.
fn five_cells() -> Window {
    let mut window = Window::signing_in(AuthPrompt::Code);
    window.theme_is("[sign_in]\ncode = \"cells\"");
    let code = CodeSent {
        length: 5,
        ..CodeSent::default()
    };
    let details = LoginDetails {
        code: Some(code),
        ..LoginDetails::default()
    };
    window.act(Action::Backend(BackendEvent::AuthDetails(details)));
    window
}

#[test]
fn a_code_is_typed_into_cells_and_sent_by_its_last_digit() {
    let mut window = five_cells();
    let types = |window: &mut Window, text: &str| {
        for digit in text.chars() {
            window.presses(Key::Character(digit.to_string()));
        }
    };
    let code = |window: &Window| {
        (
            window.state.session.auth.input.clone(),
            window.state.code_at,
        )
    };
    // They have the focus from the start
    types(&mut window, "12");
    assert_eq!(code(&window), ("12".to_owned(), 2));
    window.presses(Key::Named(NamedKey::Home));
    types(&mut window, "3");
    assert_eq!(code(&window), ("32".to_owned(), 1));
    // No letter has a place there
    types(&mut window, "a");
    assert_eq!(code(&window), ("32".to_owned(), 1));
    window.pastes("9 8-7");
    assert_eq!(code(&window), ("987".to_owned(), 3));
    window.presses(Key::Named(NamedKey::Backspace));
    assert_eq!(code(&window), ("98".to_owned(), 2));
    assert!(window.asked().is_empty());
    types(&mut window, "765");
    let asked = window.asked();
    let [BackendCommand::Auth(AuthAnswer::Text(sent))] = &asked[..] else {
        panic!("{asked:?}");
    };
    assert_eq!(sent, "98765");
}

#[test]
fn a_press_chooses_a_cell() {
    let mut window = five_cells();
    window.pastes("123");
    // Five cells and four spaces between them
    let cells = window.as_wide_as(240.0).unwrap();
    window.clicks_at((cells.x0 + 60.0, cells.center().y).into());
    window.presses(Key::Character("9".into()));
    assert_eq!(window.state.session.auth.input, "193");
}
