use tgrs_core::model::{MessageEntry, TdMessageSender};

use super::*;
use crate::{
    app::action::Action,
    ui::{component_traits::Component, tests::create_test_app_context},
};

fn pinned(id: i64, sender: i64) -> MessageEntry {
    MessageEntry::plain(id, TdMessageSender::User(sender), "pinned", 0)
}

#[test]
fn nothing_shows_without_pinned_messages() {
    let mut popup = PinnedMessagesPopup::new(create_test_app_context());
    popup.update(Action::ShowPinnedMessagesPopup);
    assert!(build(&popup).is_none());
}

#[test]
fn the_title_says_which_of_how_many_and_yours_are_marked() {
    let app_context = create_test_app_context();
    app_context.store().set_me(9);
    app_context
        .store()
        .set_open_chat_pinned(vec![pinned(1, 9), pinned(2, 2)]);
    let mut popup = PinnedMessagesPopup::new(app_context);
    popup.update(Action::ShowPinnedMessagesPopup);
    let vm = build(&popup).unwrap();
    assert_eq!(vm.title, "1/2");
    assert!(vm.message.mine);
    popup.update(Action::PinnedPopupPrevious);
    let vm = build(&popup).unwrap();
    assert_eq!(vm.title, "2/2");
    assert!(!vm.message.mine);
}
