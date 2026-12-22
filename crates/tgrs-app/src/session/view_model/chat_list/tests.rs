use tgrs_core::model::ChatFolderFilter;

use crate::{
    bridge::demo::{CHAT_ALICE, CHAT_RUST},
    session::{Action, Open, test_support::Harness},
};

#[test]
fn folders_count_unread_chats_and_mark_the_active_one() {
    let h = Harness::new();
    let vm = h.session.chat_list_vm();
    assert_eq!(vm.folders.len(), ChatFolderFilter::ALL.len());
    let all = &vm.folders[0];
    assert!(all.active && all.unread == 2 && all.icon == crate::assets::Icon::FolderAll);
    let archive = vm.folders.last().unwrap();
    assert_eq!((archive.label, archive.unread), ("Archive", 1));
}

#[test]
fn rows_show_the_open_chat_and_last_message() {
    let h = Harness::new();
    let vm = h.session.chat_list_vm();
    let alice = &vm.chats[0];
    assert_eq!(alice.chat_id, CHAT_ALICE);
    assert!(alice.selected && alice.pinned && !alice.has_draft);
    assert_eq!(alice.initials, "A");
    assert!(alice.snippet.contains("日本語"));
    assert_eq!(vm.chats[1].chat_id, CHAT_RUST);
    assert!(!vm.chats[1].selected);
}

#[test]
fn main_menu_flag_follows_the_overlay() {
    let mut h = Harness::new();
    h.act(Action::Open(Open::MainMenu));
    assert!(h.session.chat_list_vm().menu_open);
    h.act(Action::Open(Open::MainMenu));
    assert!(!h.session.chat_list_vm().menu_open);
}
