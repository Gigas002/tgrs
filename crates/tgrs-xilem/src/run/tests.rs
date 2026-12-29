use super::*;

#[test]
fn key_presses_are_written_as_the_session_knows_them() {
    let none = ModifiersState::empty();
    let named = |modifiers, key| pressed(modifiers, &Key::Named(key));
    assert_eq!(named(none, NamedKey::Escape).as_deref(), Some("escape"));
    assert_eq!(
        named(
            ModifiersState::CONTROL | ModifiersState::SHIFT,
            NamedKey::ArrowUp
        )
        .as_deref(),
        Some("ctrl-shift-up")
    );
    assert_eq!(
        pressed(ModifiersState::CONTROL, &Key::Character("f".into())).as_deref(),
        Some("ctrl-f")
    );
    assert_eq!(named(none, NamedKey::Enter), None);
}

#[test]
fn every_key_a_shortcut_uses_is_known() {
    for (chord, _) in tgrs_app::session::shortcuts::shortcuts() {
        let key = chord.rsplit('-').next().unwrap();
        let known = key.chars().count() == 1
            || [
                "escape", "up", "down", "pageup", "pagedown", "tab", "home", "end",
            ]
            .contains(&key);
        assert!(known, "{chord}");
    }
}
