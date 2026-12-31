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
    assert!(Harness::new().session.menu_vm().is_none());
}

#[test]
fn chat_menu_offers_pinned_moves_for_pinned_chats() {
    let mut h = Harness::new();
    h.act(Action::OpenMenu(Menu::Chat {
        chat_id: CHAT_ALICE,
    }));
    let m = h.session.menu_vm().unwrap();
    let l = labels(&m);
    assert!(l.contains(&"Unpin chat"));
    assert!(l.contains(&"Move pinned up"));
    assert!(m.items.last().unwrap().danger);
    assert!(m.reactions.is_empty());
}

#[test]
fn message_menu_uses_the_mouse_selection() {
    let mut h = Harness::new();
    h.act(Action::TextPress {
        message_id: 1,
        at: 6,
        clicks: 2,
    });
    h.act(Action::OpenMenu(Menu::Message {
        chat_id: CHAT_ALICE,
        message_id: 1,
    }));
    let m = h.session.menu_vm().unwrap();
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
    let l2 = h.session.menu_vm().unwrap();
    assert!(labels(&l2).contains(&"Copy text") && !labels(&l2).contains(&"Quote & Reply"));
}

#[test]
fn reactions_over_the_menu_have_an_arrow_for_more() {
    let mut h = Harness::new();
    let menu = Action::OpenMenu(Menu::Message {
        chat_id: CHAT_ALICE,
        message_id: 1,
    });
    let more = t!("menu-more-reactions");
    h.act(menu.clone());
    let inside = h.session.menu_vm().unwrap();
    assert!(inside.more_reactions.is_none() && labels(&inside).contains(&more));
    h.session.config.menus.reactions = Reactions::Strip;
    let strip = h.session.menu_vm().unwrap();
    assert_eq!(strip.reactions.len(), STRIP_REACTIONS.len());
    assert!(!labels(&strip).contains(&more));
    assert_eq!(strip.items.len() + 1, inside.items.len());
    let (emoji, react) = strip.reactions[1].clone();
    let sent = h.act(react).commands;
    let [BackendCommand::SetReaction { emoji: sent, .. }] = sent.as_slice() else {
        panic!("{sent:?}");
    };
    assert_eq!(sent, emoji);
    h.act(menu);
    assert_eq!(h.act(strip.more_reactions.unwrap()).commands.len(), 1);
}

#[test]
fn deleting_a_chat_asks_first() {
    let mut h = Harness::new();
    h.act(Action::OpenMenu(Menu::Chat {
        chat_id: CHAT_ALICE,
    }));
    let last = h.session.menu_vm().unwrap().items.pop().unwrap();
    assert_eq!(last.label, "Delete chat");
    assert!(h.act(last.action.clone()).commands.is_empty());
    let armed = h.session.menu_vm().unwrap().items.pop().unwrap();
    assert_eq!(armed.label, "Once more to confirm: delete chat");
    assert_eq!(h.act(armed.action).commands.len(), 1);
}

#[test]
fn send_menu_sends_silently_without_toggling_persistent_silent_mode() {
    let mut h = Harness::new();
    h.act(Action::SetComposerText("quiet note".into()));
    h.act(Action::OpenMenu(Menu::Send));
    let m = h.session.menu_vm().unwrap();
    #[cfg(feature = "scheduled-messages")]
    assert_eq!(m.items.len(), 4);
    #[cfg(not(feature = "scheduled-messages"))]
    assert_eq!(m.items.len(), 1);
    assert_eq!(m.items[0].icon, Some(Icon::BellOff));
    assert_eq!(m.items[0].label, "Send without sound");
    let fx = h.act(m.items[0].action.clone());
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::SendMessage { text, silent: true, .. }] if text == "quiet note"
    ));
    assert!(!h.session.composer.silent);
    assert!(h.session.menu.is_none());
}

#[test]
fn a_theme_gives_each_thing_in_a_menu_its_own_icon() {
    let icons = |own: bool| {
        let mut h = Harness::new();
        h.session.config.own_icons = own;
        h.act(Action::OpenMenu(Menu::Chat {
            chat_id: CHAT_ALICE,
        }));
        let items = h.session.menu_vm().unwrap().items;
        let icons: Vec<_> = items.iter().filter_map(|item| item.icon).collect();
        icons
    };
    let (usual, own) = (icons(false), icons(true));
    assert!(usual.iter().all(|&icon| shared(icon) == icon), "{usual:?}");
    assert!(own.contains(&Icon::Delete) && !usual.contains(&Icon::Delete));
    for (at, icon) in own.iter().enumerate() {
        assert!(!own[..at].contains(icon), "{icon:?} in {own:?}");
    }
}

#[cfg(feature = "timed-ttl")]
#[test]
fn a_theme_puts_all_that_turns_the_sound_off_in_a_menu_of_its_own() {
    let menu = |h: &mut Harness| {
        let chat_id = CHAT_ALICE;
        h.act(Action::OpenMenu(Menu::Chat { chat_id }));
        h.session.menu_vm().unwrap()
    };
    let mut h = Harness::new();
    h.session.config.menus.mute = Mute::Together;
    let mut m = menu(&mut h);
    let l = labels(&m);
    assert!(!l.contains(&"Mute for…") && !l.contains(&"Mute"), "{l:?}");
    let at = l.iter().position(|label| *label == "Mute notifications");
    let submenu = m.items.swap_remove(at.unwrap()).submenu;
    assert_eq!(submenu.len(), 4);
    let fx = h.act(submenu[0].action.clone());
    let hour = BackendCommand::MuteChatFor {
        chat_id: CHAT_ALICE,
        duration_secs: 3600,
    };
    assert_eq!(fx.commands, [hour]);
    assert!(h.session.menu.is_none());
}
