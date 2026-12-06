use super::super::tests::{list, loaded};
use super::*;
use crate::ui::tests::popup_text;
use crate::{app::action::Action, ui::component_traits::Component};

#[test]
fn a_closed_list_shows_nothing() {
    let (mut list, _rx) = list();
    list.update(Action::HideBlockedList);
    assert!(build(&list).is_none());
}

#[test]
fn it_says_loading_until_the_list_comes() {
    let (list, _rx) = list();
    let vm = build(&list).unwrap();
    assert_eq!(
        popup_text(&vm),
        ("Blocked".to_owned(), vec!["- Loading…".to_owned(),])
    );
}

#[test]
fn the_title_counts_and_names_the_unblock_key() {
    let (mut list, _rx) = list();
    list.update(loaded());
    let vm = build(&list).unwrap();
    assert_eq!(
        popup_text(&vm),
        (
            "Blocked (3) · u unblocks".to_owned(),
            vec![
                "> 👤 Spammer".to_owned(),
                "  📢 Ads Channel".to_owned(),
                "  👤 Troll".to_owned(),
            ]
        )
    );
    assert_eq!(vm.min_width, 36);
}
