use super::*;
use crate::ui::tests::create_test_app_context;

#[test]
fn a_closed_guide_shows_nothing() {
    assert!(build(&CommandGuide::new(create_test_app_context())).is_none());
}

#[test]
fn it_starts_with_its_heading_and_how_to_scroll_then_the_sections() {
    let mut guide = CommandGuide::new(create_test_app_context());
    guide.show();
    let vm = build(&guide).unwrap();
    assert_eq!(vm.title, "Command Guide");
    assert_eq!(
        vm.lines[0],
        GuideLine::heading("Command Guide - Keybindings")
    );
    assert_eq!(vm.lines[2].look, Look::Note);
    assert_eq!(vm.lines[4], GuideLine::plain("[Everywhere]"));
    assert!(
        vm.lines.iter().any(|line| line.text == "[Chat List]"),
        "every section has its heading"
    );
}

#[test]
fn a_binding_names_its_key_then_what_it_does() {
    assert_eq!(
        format_keybinding(
            &Event::Key(
                crossterm::event::KeyCode::Char('q'),
                crossterm::event::KeyModifiers::NONE
            ),
            Some(&"Quit".to_owned())
        ),
        format!("{:<20} - Quit", "q")
    );
}
