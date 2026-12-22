use super::*;
use crate::{
    bridge::{BackendCommand, demo::CHAT_ALICE},
    session::test_support::Harness,
};

fn labels(m: &MenuVm) -> Vec<&str> {
    m.items.iter().map(|i| i.label.as_str()).collect()
}

#[test]
fn no_menu_no_view_model() {
    assert!(Harness::new().session.menu_vm(None).is_none());
}

#[test]
fn chat_menu_offers_pinned_moves_for_pinned_chats() {
    let mut h = Harness::new();
    h.act(Action::OpenMenu(Menu::Chat {
        chat_id: CHAT_ALICE,
    }));
    let m = h.session.menu_vm(None).unwrap();
    let l = labels(&m);
    assert_eq!(l[0], "Unpin chat");
    assert!(l.contains(&"Move pinned up"));
    assert!(m.items.last().unwrap().danger);
    assert!(m.reactions.is_empty());
}

#[test]
fn message_menu_uses_the_mouse_selection() {
    let mut h = Harness::new();
    h.act(Action::OpenMenu(Menu::Message {
        chat_id: CHAT_ALICE,
        message_id: 1,
    }));
    let m = h.session.menu_vm(Some("Testing")).unwrap();
    let l = labels(&m);
    assert!(l.contains(&"Quote & Reply") && l.contains(&"Copy selected text"));
    assert_eq!(m.reactions.len(), QUICK_REACTIONS.len());
    let copy = m
        .items
        .iter()
        .find(|i| i.label == "Copy selected text")
        .unwrap();
    let fx = h.act(copy.action.clone());
    assert!(matches!(fx.commands.as_slice(), [BackendCommand::CopyText(t)] if t == "Testing"));
    assert!(h.session.menu.is_none());
    h.act(Action::OpenMenu(Menu::Message {
        chat_id: CHAT_ALICE,
        message_id: 1,
    }));
    let l2 = h.session.menu_vm(None).unwrap();
    assert!(labels(&l2).contains(&"Copy text") && !labels(&l2).contains(&"Quote & Reply"));
}
