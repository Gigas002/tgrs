use super::*;

fn plain() -> Modifiers {
    Modifiers::from(crossterm::event::KeyModifiers::NONE)
}

fn ctrl() -> Modifiers {
    Modifiers::from(crossterm::event::KeyModifiers::CONTROL)
}

/// The keys ratatui-explorer reads from a terminal, which tgrs used to hand it directly.
#[test]
fn keys_move_as_ratatui_explorer_moves() {
    let cases = [
        (KeyCode::Char('j'), Key::Down),
        (KeyCode::Down, Key::Down),
        (KeyCode::Char('k'), Key::Up),
        (KeyCode::Up, Key::Up),
        (KeyCode::Left, Key::Left),
        (KeyCode::Backspace, Key::Left),
        (KeyCode::Char('h'), Key::Left),
        (KeyCode::Char('l'), Key::Right),
        (KeyCode::Right, Key::Right),
        (KeyCode::Home, Key::Home),
        (KeyCode::End, Key::End),
        (KeyCode::PageUp, Key::PageUp),
        (KeyCode::PageDown, Key::PageDown),
    ];
    for (code, key) in cases {
        assert_eq!(explorer_key(code, plain()), Some(key), "{code:?}");
    }
    assert_eq!(
        explorer_key(KeyCode::Char('h'), ctrl()),
        Some(Key::ToggleHidden)
    );
    assert_eq!(explorer_key(KeyCode::Char('x'), plain()), None);
    assert_eq!(explorer_key(KeyCode::Tab, plain()), None);
}
