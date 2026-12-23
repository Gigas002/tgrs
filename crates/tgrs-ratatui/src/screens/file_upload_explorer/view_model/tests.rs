use super::*;
use crate::{
    app::action::Action,
    ui::{component_traits::Component, tests::create_test_app_context},
};

#[test]
fn a_closed_explorer_shows_nothing() {
    assert!(build(&FileUploadExplorer::new(create_test_app_context())).is_none());
}

#[test]
fn the_keys_count_the_attached_files() {
    let mut screen = FileUploadExplorer::new(create_test_app_context());
    screen.update(Action::ShowFileUploadExplorer);
    let vm = build(&screen).unwrap();
    assert!(vm.selected.starts_with("Selected: "), "{vm:?}");
    assert_eq!(vm.hint, "Enter=upload  a=attach more  Esc/q=cancel");
    screen.attached = vec!["a".to_owned(), "b".to_owned()];
    assert_eq!(
        build(&screen).unwrap().hint,
        "Enter=upload with the 2 attached  a=attach more  Esc/q=close"
    );
}
