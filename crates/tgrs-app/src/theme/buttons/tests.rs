use super::*;
use crate::theme::tests;

fn read(toml: &str) -> (Buttons, Vec<String>) {
    let (theme, warnings) = tests::read(toml);
    (theme.buttons, warnings)
}

#[test]
fn a_button_runs_an_action() {
    let (buttons, warnings) = read(
        "[buttons.archive]\nicon = 'folder_archive'\ntext = 'Archive'\naction = 'toggle_archive'",
    );
    assert_eq!(warnings, [""; 0]);
    let archive = Button {
        kind: Kind::Action(Box::new(Action::ToggleArchiveFolder)),
        icon: Some(Icon::FolderArchive),
        text: Some("Archive".to_owned()),
        when: When::Always,
    };
    assert_eq!(buttons.get("archive"), Some(&archive));
}

#[test]
fn a_button_of_tgrs_can_look_different() {
    let (buttons, warnings) = read("[buttons.send]\ntext = 'Send'");
    assert_eq!(warnings, [""; 0]);
    let send = buttons.get("send").unwrap();
    assert_eq!(send.kind, Kind::BuiltIn(BuiltIn::Send));
    assert_eq!(send.text.as_deref(), Some("Send"));
}

#[test]
fn a_button_says_when_it_is_there() {
    let (buttons, warnings) = read("[buttons.silent]\nwhen = 'channel'");
    assert_eq!(warnings, [""; 0]);
    assert_eq!(buttons.get("silent").unwrap().when, When::Channel);
    // It stays so for a theme that only draws it differently
    let (buttons, _) = read("base = 'tdesktop'\n[buttons.send]\ntext = 'Send'");
    assert_eq!(buttons.get("send").unwrap().when, When::Typed);
}

#[test]
fn a_button_needs_something_to_do_and_to_show() {
    let (buttons, warnings) = read(
        "[buttons.a]\ntext = 'A'\n[buttons.b]\naction = 'next_chat'\n\
         [buttons.c]\ntext = 'C'\naction = 'rm -rf'\n[buttons.d]\ntext = 'D'\nexec = 'ls'",
    );
    assert_eq!(buttons, Buttons::default());
    // c and d: the wrong field, and that no action is left
    assert_eq!(warnings.len(), 6, "{warnings:?}");
}

#[test]
fn an_action_has_one_name() {
    let actions = actions();
    let names: std::collections::HashSet<_> = actions.iter().map(|(name, _)| name).collect();
    assert_eq!(names.len(), actions.len());
}
