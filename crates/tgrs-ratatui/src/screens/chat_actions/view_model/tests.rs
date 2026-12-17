use super::super::tests::{group, menu_for};
use super::*;
use crate::ui::tests::popup_text;
use crate::{app::action::Action, ui::component_traits::Component};

#[test]
fn a_closed_menu_shows_nothing() {
    let (mut menu, _rx) = menu_for(group());
    menu.update(Action::HideChatActions);
    assert!(build(&menu, &Theme::default()).is_none());
}

#[test]
fn rows_name_their_keys_and_why_they_are_disabled() {
    let (menu, _rx) = menu_for(group());
    let vm = build(&menu, &Theme::default()).unwrap();
    assert_eq!(
        popup_text(&vm),
        (
            "👥 Rust".to_owned(),
            vec![
                "> m mute".to_owned(),
                "  A archive".to_owned(),
                "  P pin chat".to_owned(),
                "  u mark as unread".to_owned(),
                "- B block (not a person)".to_owned(),
                "  ! report".to_owned(),
                "- X clear history (not allowed here)".to_owned(),
                "- clear history for everyone (not allowed here)".to_owned(),
                "  D leave group".to_owned(),
            ]
        )
    );
}
