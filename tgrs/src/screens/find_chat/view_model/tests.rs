use super::*;
use crate::ui::tests::create_test_app_context;

#[test]
fn it_shows_the_hint_until_something_else_is_said() {
    let find = FindChat::new(create_test_app_context());
    let vm = build(&find);
    assert_eq!(vm.title, "Open chat by username");
    assert_eq!(vm.prompt, "@ ");
    assert_eq!(
        vm.note,
        Note::Hint("enter opens the chat, esc closes".to_owned())
    );
}

#[test]
fn searching_and_errors_replace_the_hint() {
    let mut find = FindChat::new(create_test_app_context());
    find.status = Status::Searching;
    assert_eq!(build(&find).note, Note::Progress("Searching…".to_owned()));
    find.status = Status::Error("No one is @x".to_owned());
    assert_eq!(build(&find).note, Note::Error("No one is @x".to_owned()));
}
