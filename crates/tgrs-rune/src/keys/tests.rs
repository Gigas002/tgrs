use tgrs_app::session::shortcuts::{COMPOSER_KEYS, shortcuts};

use super::*;

#[test]
fn rune_has_every_key_of_the_shortcuts() {
    let named = [
        Key::Enter,
        Key::Escape,
        Key::Up,
        Key::Down,
        Key::Left,
        Key::Right,
        Key::Home,
        Key::End,
        Key::PageUp,
        Key::PageDown,
        Key::Tab,
    ];
    let named: Vec<String> = named.iter().filter_map(name).collect();
    let shortcuts = shortcuts().into_iter().map(|(chord, _)| chord);
    for chord in shortcuts.chain(COMPOSER_KEYS.map(|(chord, _)| chord)) {
        let key = chord.rsplit('-').next().unwrap();
        let function = key
            .strip_prefix('f')
            .is_some_and(|n| n.parse::<u8>().is_ok());
        let known = key.chars().count() == 1 || function || named.iter().any(|name| name == key);
        assert!(known, "{chord}");
    }
}

#[test]
fn a_letter_is_named_the_same_with_and_without_ctrl() {
    assert_eq!(name(&Key::Command('f')), name(&Key::Text("f".into())));
    assert_eq!(name(&Key::Function(1)).as_deref(), Some("f1"));
    assert_eq!(name(&Key::CapsLock), None);
}
