use tgrs_core::model::{MessageEntry, TdMessageSender};

use super::*;
use crate::ui::tests::create_test_app_context;

#[test]
fn without_a_chat_it_says_to_pick_one() {
    let window = ChatWindow::new(create_test_app_context());
    let vm = build(&window, Rect::new(0, 0, 40, 10));
    assert_eq!(vm.title, Title::Plain("Chat".to_owned()));
    assert_eq!(
        vm.empty.as_deref(),
        Some("Select a chat to start messaging")
    );
    assert!(vm.messages.is_empty());
    assert_eq!(vm.pins, None);
}

#[test]
fn the_pinned_strip_counts_the_other_pins() {
    let app_context = create_test_app_context();
    let pinned = |id| MessageEntry::plain(id, TdMessageSender::User(2), "pinned", 0);
    app_context
        .store()
        .set_open_chat_pinned(vec![pinned(1), pinned(2), pinned(3)]);
    let window = ChatWindow::new(app_context);
    assert!(has_pins(&window));
    let vm = build(&window, Rect::new(0, 0, 40, 10));
    let pins = vm.pins.unwrap();
    assert_eq!(pins.preview, "pinned · +2 pinned");
    assert!(pins.hint.ends_with(" to browse"), "{pins:?}");
}
