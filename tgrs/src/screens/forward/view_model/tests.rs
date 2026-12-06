use super::*;
use crate::{
    app::action::Action,
    ui::{component_traits::Component, tests::create_test_app_context},
};

#[test]
fn a_closed_popup_shows_nothing() {
    assert!(build(&Forward::new(create_test_app_context())).is_none());
}

#[test]
fn the_title_counts_the_messages_and_the_option_shows_its_state() {
    let mut forward = Forward::new(create_test_app_context());
    forward.update(Action::ShowForward(7, vec![1, 2]));
    let vm = build(&forward).unwrap();
    assert_eq!(vm.title, "Forward 2 messages");
    assert_eq!(vm.option, "[ ] without the original author");
    assert_eq!(vm.empty.as_deref(), Some("No chat matches"));
    assert_eq!(vm.rows, 1);
    forward.send_copy = true;
    assert_eq!(
        build(&forward).unwrap().option,
        "[x] without the original author"
    );
}
