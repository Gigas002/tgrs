use super::*;
use crate::{
    bridge::BackendCommand,
    session::{Action, Menu, MessageOp, test_support::Harness},
};

#[test]
fn a_double_click_takes_the_word() {
    let text = "Hello Telegram Desktop!";
    assert_eq!(&text[word_at(text, 7)], "Telegram");
    assert_eq!(&text[word_at(text, 0)], "Hello");
    assert_eq!(&text[word_at(text, 18)], "Desktop!");
    assert_eq!(&text[word_at("a  b", 2)], "l");
    assert_eq!(word_at("", 0), 0..0);
    let ru = "Привет мир";
    assert_eq!(&ru[word_at(ru, 2)], "Привет");
}

fn selected(h: &Harness) -> Option<&str> {
    h.session.timeline.text_selection.as_ref()?.selected()
}

fn press(message_id: i64, at: usize, clicks: usize) -> Action {
    Action::TextPress {
        message_id,
        at,
        clicks,
    }
}

#[test]
fn dragging_selects_and_ctrl_c_copies() {
    let mut h = Harness::new();
    // "Hey! Testing the new …"
    h.act(press(1, 12, 1));
    h.act(Action::TextDrag { at: 5 });
    h.act(Action::TextRelease);
    // Moving on without the button changes nothing
    h.act(Action::TextDrag { at: 0 });
    assert_eq!(selected(&h), Some("Testing"));

    let fx = h.act(Action::CopySelected);
    assert!(matches!(fx.commands.as_slice(), [BackendCommand::CopyText(t)] if t == "Testing"));
    h.act(Action::Dismiss);
    assert_eq!(selected(&h), None);
}

#[test]
fn a_click_selects_nothing() {
    let mut h = Harness::new();
    h.act(press(1, 12, 1));
    h.act(Action::TextRelease);
    assert_eq!(h.session.timeline.text_selection, None);
}

#[test]
fn the_menu_acts_on_the_selection_and_ends_it() {
    let mut h = Harness::new();
    h.act(press(1, 6, 2));
    h.act(Action::OpenMenu(Menu::Message {
        chat_id: h.session.open_chat_id(),
        message_id: 1,
    }));
    assert_eq!(selected(&h), Some("Testing"));
    h.act(Action::Message(MessageOp::Reply, 1));
    assert_eq!(selected(&h), None);
}
