use super::*;
use tgrs_tdlib::client::SendAs;

use crate::{
    app::action::Action,
    ui::{component_traits::Component, tests::create_test_app_context},
};

#[test]
fn the_title_counts_the_files() {
    let mut popup = SendAsPopup::new(create_test_app_context());
    popup.update(Action::ShowSendAs(1, 0));
    assert_eq!(title(&popup), "Send the image as");
    popup.update(Action::ShowSendAs(3, 0));
    assert_eq!(title(&popup), "Send 3 images as");
    popup.update(Action::ShowSendAs(1, 1));
    assert_eq!(title(&popup), "Send 1 image (and 1 other file) as");
    popup.update(Action::ShowSendAs(2, 3));
    assert_eq!(title(&popup), "Send 2 images (and 3 other files) as");
}

#[test]
fn the_keys_come_from_the_keymap() {
    let popup = SendAsPopup::new(create_test_app_context());
    assert_eq!(key_label(&popup, SendAs::Photos), "p");
    assert_eq!(key_label(&popup, SendAs::Files), "d");
}

#[test]
fn a_closed_popup_shows_nothing() {
    let popup = SendAsPopup::new(create_test_app_context());
    assert!(build(&popup).is_none());
}

#[test]
fn the_choices_name_their_keys() {
    let mut popup = SendAsPopup::new(create_test_app_context());
    popup.update(Action::ShowSendAs(2, 0));
    let vm = build(&popup).unwrap();
    assert_eq!(
        crate::ui::tests::popup_text(&vm),
        (
            "Send 2 images as".to_owned(),
            vec![
                "> p as photos (compressed)".to_owned(),
                "  d as files (original quality)".to_owned(),
            ]
        )
    );
}
