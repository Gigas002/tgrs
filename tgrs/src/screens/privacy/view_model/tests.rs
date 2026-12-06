use super::super::tests::{loaded, popup};
use super::*;
use crate::ui::tests::popup_text;
use crate::{app::action::Action, ui::component_traits::Component};

#[test]
fn a_closed_popup_shows_nothing() {
    let (mut popup, _rx) = popup();
    popup.update(Action::HidePrivacy);
    assert!(build(&popup).is_none());
}

#[test]
fn it_says_loading_until_the_settings_come() {
    let (popup, _rx) = popup();
    let vm = build(&popup).unwrap();
    assert_eq!(
        popup_text(&vm),
        (
            "Privacy · Enter changes".to_owned(),
            vec!["- Loading…".to_owned(),]
        )
    );
}

#[test]
fn settings_line_up_their_values() {
    let (mut popup, _rx) = popup();
    popup.update(loaded());
    let vm = build(&popup).unwrap();
    assert_eq!(
        popup_text(&vm),
        (
            "Privacy · Enter changes".to_owned(),
            vec![
                "> Last seen & online  My contacts (+1)".to_owned(),
                "  Phone number        Nobody".to_owned(),
                "  Find me by number   My contacts".to_owned(),
                "  Read time           Shown".to_owned(),
            ]
        )
    );
}
