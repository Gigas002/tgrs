use std::{sync::Arc, time::Duration};

use tgrs_app::{
    bridge::BackendEvent,
    session::{Input, SystemClock},
    settings::{SharedCliOverrides, SharedSettings},
};
use tgrs_client::store::Store;

use super::*;
use crate::state::{AppState, XEvent};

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
fn some_keys_choose_a_suggestion() {
    let does = |modifiers, key| {
        let chord = pressed(modifiers, &Key::Named(key)).unwrap();
        suggestion_key(&chord)
    };
    let none = ModifiersState::empty();
    let down = does(none, NamedKey::ArrowDown);
    assert!(matches!(down, Some(Action::StepAutocomplete(1))));
    let up = does(none, NamedKey::ArrowUp);
    assert!(matches!(up, Some(Action::StepAutocomplete(-1))));
    let tab = does(none, NamedKey::Tab);
    assert!(matches!(tab, Some(Action::AcceptAutocomplete(None))));
    assert!(does(ModifiersState::CONTROL, NamedKey::Tab).is_none());
}

#[test]
fn a_question_has_keys_of_its_own() {
    let none = ModifiersState::empty();
    let does = |key| question_press(none, &Key::Named(key));
    assert!(matches!(
        does(NamedKey::Enter),
        Some(Action::AnswerQuestion)
    ));
    assert!(matches!(does(NamedKey::Space), Some(Action::CheckQuestion)));
    assert!(matches!(
        does(NamedKey::Escape),
        Some(Action::CloseQuestion)
    ));
    assert!(does(NamedKey::Tab).is_none());
    let search = question_press(ModifiersState::CONTROL, &Key::Character("f".into()));
    assert!(search.is_none());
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

/// The app's state before the event loop starts, with a theme that shows notices for
/// `status_time`. Nobody listens at the other end of its channels.
fn state(status_time: Duration) -> AppState {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().as_os_str().to_owned();
    let mut settings = SharedSettings::resolve(SharedCliOverrides::default(), &|k| {
        matches!(
            k,
            "HOME" | "XDG_CONFIG_HOME" | "XDG_DATA_HOME" | "XDG_STATE_HOME" | "XDG_CACHE_HOME"
        )
        .then(|| home.clone())
    })
    .unwrap();
    settings.theme.panels.status_time = status_time;
    let (cmd_tx, _cmd_rx) = tokio::sync::mpsc::unbounded_channel();
    let (_ev_tx, ev_rx) = tokio::sync::mpsc::unbounded_channel();
    let (_sc_tx, sc_rx) = tokio::sync::mpsc::unbounded_channel();
    let (_th_tx, th_rx) = tokio::sync::mpsc::unbounded_channel();
    let (fonts_tx, _fonts_rx) = std::sync::mpsc::channel();
    AppState::new(
        settings,
        Arc::new(Store::default()),
        (cmd_tx, ev_rx),
        sc_rx,
        th_rx,
        fonts_tx,
        Arc::new(SystemClock),
    )
}

#[test]
fn a_notice_goes_away_by_itself() {
    let mut state = state(Duration::ZERO);
    let sent = BackendEvent::Status("Sent".to_owned(), false);
    state.handle(XEvent::Backend(sent));
    assert!(state.session.status.is_some());
    state.handle(XEvent::Tick);
    assert!(state.session.status.is_none());
}

#[test]
fn quit_action_sets_running_false() {
    let mut state = state(Duration::from_secs(5));
    assert!(state.running);
    state.dispatch(Action::Quit);
    assert!(!state.running, "Action::Quit must set running = false");

    // Context-aware Ctrl+K: inserts link when composer is focused & non-empty.
    state.focus_moved(Input::Composer, true);
    state.dispatch(Action::SetComposerText("click here".into()));
    state.handle(XEvent::Shortcut(KeyPress::CtrlK));
    assert_eq!(state.session.composer.text, "[click here](https://)");
}
