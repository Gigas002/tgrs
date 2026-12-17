use super::super::tests::{list, loaded};
use super::*;
use crate::ui::tests::popup_text;
use crate::{app::action::Action, ui::component_traits::Component};

#[test]
fn a_closed_list_shows_nothing() {
    let (mut list, _rx) = list();
    list.update(Action::HideSessions);
    assert!(build(&list).is_none());
}

#[test]
fn it_says_loading_until_the_sessions_come() {
    let (list, _rx) = list();
    let vm = build(&list).unwrap();
    assert_eq!(
        popup_text(&vm),
        ("Sessions".to_owned(), vec!["- Loading…".to_owned(),])
    );
}

#[test]
fn sessions_show_their_device_and_summary() {
    let (mut list, _rx) = list();
    list.update(loaded());
    let vm = build(&list).unwrap();
    assert_eq!(popup_text(&vm), (
        "Sessions (3) · D logs out · T all others".to_owned(),
        vec![
            "> 💻 tgrs 1.0 · Pixel 8 · Android 14 · Berlin, Germany · 12:30 (this app)".to_owned(),
            "  📱 Telegram Android · Pixel 8 · Android 14 · Berlin, Germany · 12:30".to_owned(),
            "  🌐 Telegram Web · Pixel 8 · Android 14 · Berlin, Germany · 12:30 (new, unconfirmed)".to_owned(),
        ]
    ));
}
