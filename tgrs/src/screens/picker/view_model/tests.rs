use super::super::tests::{picker, reactions};
use super::*;
use crate::ui::tests::popup_text;
use crate::{app::action::Action, ui::component_traits::Component};

#[test]
fn a_closed_picker_shows_nothing() {
    let (picker, _rx) = picker();
    assert!(build(&picker).is_none());
}

#[test]
fn reactions_are_numbered_and_chosen_ones_marked() {
    let (mut picker, _rx) = picker();
    picker.update(Action::ShowPicker(reactions()));
    let vm = build(&picker).unwrap();
    assert_eq!(
        popup_text(&vm),
        (
            "Choose reaction".to_owned(),
            vec!["> 1 👍  remove".to_owned(), "  2 ❤".to_owned(),]
        )
    );
    assert_eq!(vm.min_width, 28);
}
