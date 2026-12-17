use super::super::tests::menu_with;
use super::*;
use crate::ui::tests::popup_text;
use crate::{
    app::action::Action,
    ui::{component_traits::Component, tests::create_mock_message},
};

#[test]
fn a_closed_menu_shows_nothing() {
    let (mut menu, _rx) = menu_with(vec![create_mock_message(1, "hi")]);
    menu.update(Action::HideMessageActions);
    assert!(build(&menu, &Theme::default()).is_none());
}

#[test]
fn rows_name_their_keys_and_why_they_are_disabled() {
    let (mut menu, _rx) = menu_with(vec![create_mock_message(1, "hi")]);
    menu.update(Action::ShowMessageActionsFor(1));
    let vm = build(&menu, &Theme::default()).unwrap();
    assert_eq!(
        popup_text(&vm),
        (
            "Message actions".to_owned(),
            vec![
                "> y copy message".to_owned(),
                "  r react".to_owned(),
                "  R reply".to_owned(),
                "  f forward message".to_owned(),
                "- d delete for everyone (not your message)".to_owned(),
                "- e edit message (not your message)".to_owned(),
                "- E edit in editor (not your message)".to_owned(),
                "- o open URL (no links)".to_owned(),
                "- x open media (no media)".to_owned(),
                "- s download file (no media)".to_owned(),
                "- g go to replied message (not a reply)".to_owned(),
                "  P pin message".to_owned(),
                "  L copy message link".to_owned(),
                "- D delete for me (not your message)".to_owned(),
                "  ! report message".to_owned(),
            ]
        )
    );
}
