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

#[test]
fn quit_action_sets_running_false() {
    use std::sync::Arc;
    use tgrs_app::settings::{SharedCliOverrides, SharedSettings};
    use tgrs_client::store::Store;

    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().as_os_str().to_owned();
    let settings = SharedSettings::resolve(SharedCliOverrides::default(), &|k| {
        matches!(
            k,
            "HOME" | "XDG_CONFIG_HOME" | "XDG_DATA_HOME" | "XDG_STATE_HOME" | "XDG_CACHE_HOME"
        )
        .then(|| home.clone())
    })
    .unwrap();
    let (cmd_tx, _cmd_rx) = tokio::sync::mpsc::unbounded_channel();
    let (_ev_tx, ev_rx) = tokio::sync::mpsc::unbounded_channel();
    let (_sc_tx, sc_rx) = tokio::sync::mpsc::unbounded_channel();
    let (_th_tx, th_rx) = tokio::sync::mpsc::unbounded_channel();
    let (fonts_tx, _fonts_rx) = std::sync::mpsc::channel();
    let mut state = crate::state::AppState::new(
        settings,
        Arc::new(Store::default()),
        (cmd_tx, ev_rx),
        sc_rx,
        th_rx,
        fonts_tx,
    );
    assert!(state.running);
    state.dispatch(Action::Quit);
    assert!(!state.running, "Action::Quit must set running = false");

    // Context-aware Ctrl+K: inserts link when composer is focused & non-empty.
    state.composer_focused = true;
    state.dispatch(Action::SetComposerText("click here".into()));
    state.handle(crate::state::XEvent::Shortcut(KeyPress::CtrlK));
    assert_eq!(state.session.composer.text, "[click here](https://)");
}
