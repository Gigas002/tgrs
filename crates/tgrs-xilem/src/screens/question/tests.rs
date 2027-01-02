use std::sync::atomic::Ordering;

use tgrs_app::{
    bridge::BackendCommand,
    session::{Action, MessageOp},
};
use xilem::masonry::kurbo::Point;

use crate::test_support::Window;

/// What is asked before a message is deleted.
const ASKED: &str = "Do you want to delete this message?";

/// Asks in a box whether a message of Alice's is to be deleted.
fn asks() -> Window {
    let mut window = Window::with_chats();
    window.theme_is("base = \"tdesktop\"");
    window.has_no_backend();
    window.act(Action::Message(MessageOp::DeletePrompt, 1));
    assert!(window.place(ASKED).is_some());
    window.asked();
    window
}

/// Whether the message was deleted for the other person too; `None` if it wasn't deleted.
fn deleted(window: &mut Window) -> Option<bool> {
    assert!(window.place(ASKED).is_none(), "it is still asked");
    window.asked().iter().find_map(|command| match command {
        BackendCommand::DeleteMessages { revoke, .. } => Some(*revoke),
        _ => None,
    })
}

#[test]
fn the_box_is_as_large_as_telegrams() {
    let window = asks();
    let card = window.as_wide_as(320.0).expect("no box");
    // The text, what to check 20 under it, and the buttons
    assert_eq!(card.height(), 22.0 + 22.0 + 20.0 + 22.0 + 8.0 + 54.0);
    let words = window.place(ASKED).unwrap();
    assert_eq!((words.x0 - card.x0, words.y0 - card.y0), (24.0, 22.0));
    let label = window.place("Also delete for Alice").unwrap();
    assert_eq!(label.x0 - words.x0, 22.0 + 12.0);
}

#[test]
fn a_yes_deletes_for_both_unless_unchecked() {
    let mut window = asks();
    window.clicks("Delete");
    assert_eq!(deleted(&mut window), Some(true));
    let mut window = asks();
    window.clicks("Also delete for Alice");
    window.clicks("Delete");
    assert_eq!(deleted(&mut window), Some(false));
}

#[test]
fn a_no_deletes_nothing() {
    let mut window = asks();
    window.clicks("Cancel");
    assert_eq!(deleted(&mut window), None);
    let mut window = asks();
    window.clicks_at(Point::new(10.0, 10.0));
    assert_eq!(deleted(&mut window), None);
}

#[test]
fn it_takes_the_keys_while_it_is_open() {
    let mut window = asks();
    let takes = |window: &Window| window.state.keys.question.load(Ordering::Relaxed);
    assert!(takes(&window));
    window.act(Action::CloseQuestion);
    assert!(!takes(&window));
}
