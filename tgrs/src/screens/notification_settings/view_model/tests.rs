use super::super::tests::{loaded, popup};
use super::*;
use crate::ui::tests::popup_text;
use crate::{app::action::Action, ui::component_traits::Component};

#[test]
fn a_closed_popup_shows_nothing() {
    let (mut popup, _rx) = popup();
    popup.update(Action::HideNotificationSettings);
    assert!(build(&popup, &Theme::default()).is_none());
}

#[test]
fn it_says_loading_until_the_settings_come() {
    let (popup, _rx) = popup();
    let vm = build(&popup, &Theme::default()).unwrap();
    assert_eq!(
        popup_text(&vm),
        (
            "Notifications · enter toggles · saved in Telegram for every device".to_owned(),
            vec!["- Loading…".to_owned(),]
        )
    );
}

#[test]
fn headers_and_options_with_their_values() {
    let (mut popup, _rx) = popup();
    popup.update(loaded(true));
    let vm = build(&popup, &Theme::default()).unwrap();
    assert_eq!(
        popup_text(&vm),
        (
            "Notifications · enter toggles · saved in Telegram for every device".to_owned(),
            vec![
                "  This chat · Ferris".to_owned(),
                ">   Notifications         default (on)".to_owned(),
                "    Message preview       off".to_owned(),
                "  Private chats".to_owned(),
                "    Notifications         on".to_owned(),
                "    Message preview       on".to_owned(),
                "  Groups".to_owned(),
                "    Notifications         on".to_owned(),
                "    Message preview       on".to_owned(),
                "    Mentions and replies  on".to_owned(),
                "    Pinned messages       off".to_owned(),
                "  Channels".to_owned(),
                "    Notifications         off".to_owned(),
                "    Message preview       on".to_owned(),
                "    Pinned messages       off".to_owned(),
            ]
        )
    );
}
