use super::*;

fn press(key: Key, modifiers: Modifiers, composer: Option<&str>) -> (Pressed, Vec<Event>) {
    let mut input = RawInput {
        events: vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }],
        ..Default::default()
    };
    let pressed = take(&mut input, composer);
    (pressed, input.events)
}

#[test]
fn a_shortcut_is_not_written() {
    let (pressed, left) = press(Key::F, Modifiers::CTRL, Some("text"));
    assert_eq!(pressed.actions.len(), 1);
    assert!(left.is_empty());
}

#[test]
fn copying_is_for_text_boxes_too() {
    let (pressed, left) = press(Key::C, Modifiers::CTRL, None);
    assert!(matches!(pressed.actions[..], [Action::CopySelected]));
    assert_eq!(left, [Event::Copy]);
}

#[test]
fn up_edits_the_last_message_in_an_empty_composer_only() {
    let (pressed, left) = press(Key::ArrowUp, Modifiers::NONE, Some(""));
    assert!(matches!(pressed.actions[..], [Action::EditLastOwn]));
    assert!(left.is_empty());
    for composer in [Some("text"), None] {
        let (pressed, left) = press(Key::ArrowUp, Modifiers::NONE, composer);
        assert!(pressed.actions.is_empty());
        assert_eq!(left.len(), 1);
    }
}

#[test]
fn marks_are_for_the_composer() {
    let (pressed, left) = press(Key::B, Modifiers::CTRL, Some("text"));
    assert_eq!(pressed.marks, Some("**"));
    assert!(left.is_empty());
    assert_eq!(press(Key::B, Modifiers::CTRL, None).0.marks, None);
}

#[test]
fn pasting_asks_for_files_in_the_composer_only() {
    let (pressed, _) = press(Key::V, Modifiers::CTRL, Some(""));
    assert!(pressed.paste);
    assert!(matches!(pressed.actions[..], [Action::PasteIfNoText]));
    let (pressed, _) = press(Key::V, Modifiers::CTRL, None);
    assert!(pressed.paste && pressed.actions.is_empty());
}

#[test]
fn egui_has_every_key_of_the_shortcuts() {
    for (chord, _) in tgrs_app::session::shortcuts::shortcuts() {
        let name = chord.rsplit('-').next().unwrap();
        let known = Key::ALL.iter().any(|key| key.name().to_lowercase() == name);
        assert!(known, "{chord}");
    }
}
