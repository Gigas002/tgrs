use super::*;
use crate::{
    bridge::demo::CHAT_ALICE,
    session::{Action, Open, test_support::Harness},
};

#[test]
fn header_names_the_open_chat() {
    let h = Harness::new();
    let vm = h.session.chat_vm(true).unwrap();
    assert_eq!(
        (vm.header.chat_id, vm.header.title.as_str()),
        (CHAT_ALICE, "Alice")
    );
    assert!(!vm.header.is_forum && !vm.is_group);
    assert!(vm.selection.is_none());
    assert!(!vm.corner.down);
    assert!(h.session.chat_vm(false).unwrap().corner.down);
}

#[test]
fn selection_replaces_the_header_actions() {
    let mut h = Harness::new();
    h.act(Action::ToggleSelect(1));
    h.act(Action::ToggleSelect(2));
    let bar = h.session.chat_vm(true).unwrap().selection.unwrap();
    assert_eq!(bar.forward, "Forward (2)");
    assert_eq!(bar.delete, "Delete (2)");
}

#[test]
fn header_flags_follow_open_overlays() {
    let mut h = Harness::new();
    h.act(Action::Open(Open::Profile(CHAT_ALICE)));
    let vm = h.session.chat_vm(true).unwrap();
    assert!(vm.header.profile_open && !vm.header.search_open);
}

#[test]
fn rows_map_to_view_models() {
    let h = Harness::new();
    assert!(matches!(h.session.row_vm(0, false), Some(RowVm::Day(_))));
    let messages = (0..h.session.timeline.rows.len())
        .filter_map(|i| h.session.row_vm(i, false))
        .filter(|r| matches!(r, RowVm::Message(_)))
        .count();
    assert_eq!(messages, 5);
    assert!(h.session.row_vm(999, false).is_none());
}

#[test]
fn unread_label_pluralizes() {
    assert_eq!(unread_label(1), "1 unread message");
    assert_eq!(unread_label(3), "3 unread messages");
}
