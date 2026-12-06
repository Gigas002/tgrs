use super::*;
use crate::ui::{component_traits::HandleFocus, tests::create_test_app_context};

#[test]
fn every_field_shows_and_the_username_has_its_at() {
    let editor = EditProfile::new(create_test_app_context());
    let vm = build(&editor);
    assert_eq!(vm.title, "Edit your profile");
    assert_eq!(vm.fields.len(), ProfileField::ALL.len());
    let username = vm
        .fields
        .iter()
        .find(|field| field.prefix == "@")
        .expect("the username field");
    assert_eq!(username.label, ProfileField::Username.label());
    assert_eq!(vm.fields.iter().filter(|field| field.active).count(), 1);
}

#[test]
fn no_cursor_while_loading() {
    let mut editor = EditProfile::new(create_test_app_context());
    editor.focus();
    editor.status = Status::Loading;
    let vm = build(&editor);
    assert_eq!(vm.status, Note::Progress("Loading…".to_owned()));
    assert!(!vm.cursor);
    editor.status = Status::Hint;
    assert!(build(&editor).cursor);
}
