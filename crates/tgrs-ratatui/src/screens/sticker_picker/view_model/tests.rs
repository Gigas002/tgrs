use tgrs_core::model::{StickerEntry, StickerSetEntry};

use super::*;
use crate::{
    app::action::Action,
    ui::{component_traits::Component, tests::create_test_app_context},
};

fn sticker(id: i64, emoji: &str) -> StickerEntry {
    StickerEntry {
        id,
        file_id: id as i32,
        emoji: emoji.to_owned(),
        ..StickerEntry::default()
    }
}

#[test]
fn it_says_why_there_is_nothing_to_pick() {
    let mut picker = StickerPicker::new(create_test_app_context());
    assert_eq!(
        build(&picker).placeholder.as_deref(),
        Some("Loading sticker sets…")
    );
    picker.update(Action::StickerSetsLoaded(Vec::new()));
    assert_eq!(
        build(&picker).placeholder.as_deref(),
        Some("No sticker sets installed")
    );
}

#[test]
fn the_tabs_and_the_selected_sticker() {
    let mut picker = StickerPicker::new(create_test_app_context());
    picker.update(Action::StickerSetsLoaded(vec![StickerSetEntry::recent(
        vec![sticker(1, "😀"), sticker(2, "😂")],
    )]));
    picker.update(Action::StickerPickerRight);
    let vm = build(&picker);
    assert_eq!(vm.placeholder, None);
    assert_eq!(vm.tabs.len(), 1);
    assert_eq!(vm.stickers, ["😀", "😂"]);
    assert_eq!(vm.selected, 1);
    assert_eq!(vm.footer, Some(("😂".to_owned(), "  2/2".to_owned())));
}
