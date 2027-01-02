use tgrs_core::model::{ChatCommand, ChatPeerKind};

use super::*;
use crate::{
    bridge::demo::{CHAT_ALICE, CHAT_RUST},
    session::{Menu, MessageOp, test_support::Harness},
    theme::menus::Confirm,
};

/// A session that asks in a box.
fn asks() -> Harness {
    let mut h = Harness::new();
    h.session.config.menus.confirm = Confirm::Box;
    h
}

/// Checks the box of the open question if `check`, says yes, and gives what is sent.
fn yes(h: &mut Harness, check: bool) -> Vec<BackendCommand> {
    assert!(h.session.question.is_some(), "nothing is asked");
    if check {
        h.act(Action::CheckQuestion);
    }
    let sent = h.act(Action::AnswerQuestion).commands;
    assert!(h.session.question.is_none(), "it is still asked");
    sent
}

/// Whether the messages that these commands delete are deleted for everyone.
fn revokes(sent: &[BackendCommand]) -> bool {
    match sent {
        [BackendCommand::DeleteMessages { revoke, .. }] => *revoke,
        other => panic!("nothing is deleted: {other:?}"),
    }
}

/// The open chat becomes a group whose members have copies of its messages.
fn in_a_basic_group(h: &mut Harness) {
    let mut chats = h.session.store.chats();
    chats.get_mut(&CHAT_ALICE).unwrap().peer = ChatPeerKind::BasicGroup { group_id: 7 };
}

#[test]
fn deleting_asks_and_forgets_the_menu() {
    let mut h = asks();
    h.act(Action::OpenMenu(Menu::Message {
        chat_id: CHAT_ALICE,
        message_id: 1,
    }));
    let fx = h.act(Action::Message(MessageOp::DeletePrompt, 1));
    assert!(fx.commands.is_empty(), "{:?}", fx.commands);
    assert!(h.session.menu.is_none());
    // The other person's copy goes too, unless the box is unchecked
    assert!(revokes(&yes(&mut h, false)));
    h.act(Action::Message(MessageOp::DeletePrompt, 1));
    assert!(!revokes(&yes(&mut h, true)));
}

#[test]
fn no_answer_deletes_nothing() {
    let mut h = asks();
    for close in [Action::CloseQuestion, Action::Dismiss] {
        h.act(Action::Message(MessageOp::DeletePrompt, 1));
        let fx = h.act(close);
        assert!(h.session.question.is_none() && fx.commands.is_empty());
        assert!(h.act(Action::AnswerQuestion).commands.is_empty());
    }
}

#[test]
fn what_others_wrote_in_a_basic_group_stays_for_them() {
    let mut h = asks();
    in_a_basic_group(&mut h);
    let own = |h: &Harness, id| h.session.is_own(h.session.timeline.message(id).unwrap());
    assert!(!own(&h, 1) && own(&h, 2));
    h.act(Action::Message(MessageOp::DeletePrompt, 1));
    assert!(!revokes(&yes(&mut h, false)));
    h.act(Action::Message(MessageOp::DeletePrompt, 2));
    assert!(revokes(&yes(&mut h, false)));
}

#[test]
fn a_message_of_a_supergroup_goes_for_everyone() {
    let mut h = asks();
    h.act(Action::OpenChat(CHAT_RUST));
    h.backend_opens(CHAT_RUST);
    h.act(Action::Message(MessageOp::DeletePrompt, 10));
    assert!(revokes(&yes(&mut h, false)));
}

#[test]
fn selected_messages_are_asked_about_at_once() {
    let mut h = asks();
    h.act(Action::Message(MessageOp::Select, 1));
    h.act(Action::ToggleSelect(2));
    h.act(Action::DeleteSelected(true));
    assert_eq!(h.session.timeline.selected_ids(), [1, 2]);
    let sent = yes(&mut h, false);
    assert!(
        matches!(&sent[..], [BackendCommand::DeleteMessages { message_ids, .. }] if message_ids[..] == [1, 2]),
        "{sent:?}"
    );
    assert!(h.session.timeline.selected.is_empty());
}

#[test]
fn a_pin_is_for_both_or_tells_the_group() {
    let flags = |sent: &[BackendCommand]| match sent {
        [
            BackendCommand::PinMessage {
                pin,
                silent,
                only_for_self,
                ..
            },
        ] => (*pin, *silent, *only_for_self),
        other => panic!("nothing is pinned: {other:?}"),
    };
    let mut h = asks();
    h.act(Action::Message(MessageOp::PinPrompt, 1));
    assert_eq!(flags(&yes(&mut h, false)), (true, false, true));
    h.act(Action::Message(MessageOp::TogglePin, 1));
    assert_eq!(flags(&yes(&mut h, true)), (true, false, false));
    h.act(Action::OpenChat(CHAT_RUST));
    h.backend_opens(CHAT_RUST);
    h.act(Action::Message(MessageOp::PinPrompt, 10));
    assert_eq!(flags(&yes(&mut h, false)), (true, false, false));
    h.act(Action::Message(MessageOp::PinPrompt, 10));
    assert_eq!(flags(&yes(&mut h, true)), (true, true, false));
}

#[test]
fn history_goes_for_both_when_checked() {
    let mut h = asks();
    let record = |h: &Harness, all: bool| {
        let mut chats = h.session.store.chats();
        let chat = chats.get_mut(&CHAT_ALICE).unwrap();
        chat.can_be_deleted_only_for_self = true;
        chat.can_be_deleted_for_all_users = all;
    };
    let run = |command| Action::Confirm {
        key: "clear".into(),
        action: Box::new(Action::Chat(ChatOp::Run(command), CHAT_ALICE)),
    };
    let commands = |sent: &[BackendCommand]| {
        let commands = sent.iter().map(|sent| match sent {
            BackendCommand::Chat { command, .. } => *command,
            other => panic!("{other:?}"),
        });
        commands.collect::<Vec<_>>()
    };
    record(&h, true);
    h.act(run(ChatCommand::ClearHistory));
    let sent = yes(&mut h, false);
    assert_eq!(commands(&sent), [ChatCommand::ClearHistory]);
    h.act(run(ChatCommand::ClearHistory));
    let sent = yes(&mut h, true);
    assert_eq!(commands(&sent), [ChatCommand::ClearHistoryForEveryone]);
    h.act(run(ChatCommand::Remove));
    let sent = yes(&mut h, true);
    let both = [ChatCommand::ClearHistoryForEveryone, ChatCommand::Remove];
    assert_eq!(commands(&sent), both);
    // Where it can't go for both, there is nothing to check
    record(&h, false);
    h.act(run(ChatCommand::ClearHistory));
    assert!(h.session.question_vm().unwrap().check.is_none());
}

#[test]
fn the_other_look_asks_by_a_second_press() {
    let mut h = Harness::new();
    let log_out = Action::Confirm {
        key: "log out".into(),
        action: Box::new(Action::Command(BackendCommand::LogOut)),
    };
    h.act(log_out.clone());
    assert!(h.session.question.is_none());
    let sent = h.act(log_out.clone()).commands;
    assert!(matches!(&sent[..], [BackendCommand::LogOut]), "{sent:?}");

    let mut h = asks();
    assert!(h.act(log_out).commands.is_empty());
    let sent = yes(&mut h, false);
    assert!(matches!(&sent[..], [BackendCommand::LogOut]), "{sent:?}");
}

#[test]
fn shortcuts_wait_for_the_answer() {
    let mut h = asks();
    let works = |h: &Harness| {
        ["ctrl-f", "enter", "escape", "ctrl-q"].map(|c| h.session.shortcut(c).is_some())
    };
    assert_eq!(works(&h), [true, false, true, true]);
    h.act(Action::Message(MessageOp::DeletePrompt, 1));
    assert_eq!(works(&h), [false, true, true, true]);
}
