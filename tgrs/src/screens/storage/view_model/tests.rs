use super::super::tests::{loaded, popup};
use super::*;
use crate::ui::tests::popup_text;
use crate::{app::action::Action, ui::component_traits::Component};

#[test]
fn a_closed_popup_shows_nothing() {
    let (mut popup, _rx) = popup();
    popup.update(Action::HideStorage);
    assert!(build(&popup).is_none());
}

#[test]
fn it_says_loading_until_the_usage_comes() {
    let (popup, _rx) = popup();
    let vm = build(&popup).unwrap();
    assert_eq!(
        popup_text(&vm),
        ("Storage".to_owned(), vec!["- Loading…".to_owned(),])
    );
}

#[test]
fn the_summary_comes_first_and_the_chats_are_selectable() {
    let (mut popup, _rx) = popup();
    popup.update(loaded());
    let vm = build(&popup).unwrap();
    assert_eq!(
        popup_text(&vm),
        (
            "Storage · 7.0 MiB · C clear all · D clear chat".to_owned(),
            vec![
                "- Files 6.0 MiB (9 files) · Database 1.0 MiB · Log 0 B".to_owned(),
                "> Rust · 4.0 MiB · 3 files".to_owned(),
                "  Family · 1.0 MiB · 3 files".to_owned(),
                "  Other files · 1.0 MiB · 3 files".to_owned(),
            ]
        )
    );
}
