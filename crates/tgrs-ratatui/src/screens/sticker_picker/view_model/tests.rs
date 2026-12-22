use tgrs_app::{
    bridge::BackendEvent,
    session::{Action as SessionAction, composer::PickerTab},
};
use tgrs_core::model::{StickerEntry, StickerSetEntry};

use super::*;
use crate::{
    app::{action::Action, context::AppContext},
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

/// What the picker shows once the session has `sets`.
fn shown(context: &AppContext, screen: &mut StickerPicker) -> PickerVm {
    screen.update(Action::SessionChanged);
    let picker = context.session().composer_vm().picker.unwrap();
    build(screen, &picker)
}

fn opened() -> (std::sync::Arc<AppContext>, StickerPicker) {
    let context = create_test_app_context();
    context.store().set_open_chat_id_i64(1);
    context.act(SessionAction::TogglePicker);
    context.act(SessionAction::SetPickerTab(PickerTab::Stickers));
    let screen = StickerPicker::new(std::sync::Arc::clone(&context));
    (context, screen)
}

fn came(context: &AppContext, sets: Vec<StickerSetEntry>) {
    let event = BackendEvent::StickerSetsLoaded(sets);
    context.act(SessionAction::Backend(event));
}

#[test]
fn it_says_why_there_is_nothing_to_pick() {
    let (context, mut screen) = opened();
    let loading = shown(&context, &mut screen).placeholder;
    came(&context, Vec::new());
    let empty = shown(&context, &mut screen).placeholder;
    assert!(loading.is_some() && empty.is_some());
    assert_ne!(loading, empty);
}

#[test]
fn the_tabs_and_the_selected_sticker() {
    let (context, mut screen) = opened();
    let recent = StickerSetEntry::recent(vec![sticker(1, "😀"), sticker(2, "😂")]);
    came(&context, vec![recent]);
    screen.update(Action::SessionChanged);
    screen.update(Action::StickerPickerRight);
    let vm = shown(&context, &mut screen);
    assert_eq!(vm.placeholder, None);
    assert_eq!(vm.tabs.len(), 1);
    assert_eq!(vm.stickers, ["😀", "😂"]);
    assert_eq!(vm.selected, 1);
    assert_eq!(vm.footer, Some(("😂".to_owned(), "  2/2".to_owned())));
}
