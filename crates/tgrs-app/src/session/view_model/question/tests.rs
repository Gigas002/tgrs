use super::*;
use crate::{
    bridge::demo::{CHAT_ALICE, CHAT_ARCHIVE, CHAT_RUST},
    session::{MessageOp, test_support::Harness},
    theme::menus::Confirm,
};

/// What is asked by this action.
fn asked(h: &mut Harness, action: Action) -> QuestionVm {
    h.session.config.menus.confirm = Confirm::Box;
    h.act(action);
    h.session.question_vm().expect("nothing is asked")
}

/// What is asked before this action.
fn before(h: &mut Harness, action: Action) -> QuestionVm {
    let ask = Action::Confirm {
        key: "it".into(),
        action: Box::new(action),
    };
    asked(h, ask)
}

#[test]
fn nothing_is_asked_at_first() {
    assert_eq!(Harness::new().session.question_vm(), None);
}

#[test]
fn deleting_names_the_other_person() {
    let mut h = Harness::new();
    let vm = asked(&mut h, Action::Message(MessageOp::DeletePrompt, 1));
    assert_eq!(vm.text, "Do you want to delete this message?");
    assert_eq!(vm.check, Some(("Also delete for Alice".into(), true)));
    assert_eq!((vm.yes, vm.danger), ("Delete", true));
    h.act(Action::CheckQuestion);
    let (_, checked) = h.session.question_vm().unwrap().check.unwrap();
    assert!(!checked);
}

#[test]
fn deleting_in_a_group_says_for_whom() {
    let mut h = Harness::new();
    h.act(Action::OpenChat(CHAT_RUST));
    h.backend_opens(CHAT_RUST);
    h.act(Action::Message(MessageOp::Select, 10));
    h.act(Action::ToggleSelect(11));
    let vm = asked(&mut h, Action::DeleteSelected(false));
    let text = "Do you want to delete 2 messages?\n\nThis will delete them for everyone in this \
                chat.";
    assert_eq!((vm.text.as_str(), vm.check), (text, None));
}

#[test]
fn pinning_destroys_nothing() {
    let mut h = Harness::new();
    let vm = asked(&mut h, Action::Message(MessageOp::PinPrompt, 1));
    assert_eq!(vm.text, "Would you like to pin this message?");
    assert_eq!(vm.check, Some(("Also pin for Alice".into(), false)));
    assert_eq!((vm.yes, vm.danger), ("Pin", false));
}

#[test]
fn every_action_has_words_of_its_own() {
    let mut h = Harness::new();
    let run = |command, chat_id| Action::Chat(ChatOp::Run(command), chat_id);
    for (action, text, yes) in [
        (
            run(ChatCommand::Remove, CHAT_RUST),
            "Are you sure you want to leave this group?",
            "Leave",
        ),
        (
            run(ChatCommand::Remove, CHAT_ARCHIVE),
            "Are you sure you want to leave this channel?",
            "Leave",
        ),
        (
            run(ChatCommand::ClearHistory, CHAT_ALICE),
            "Are you sure you want to delete all message history with Alice?\n\nThis action \
             cannot be undone.",
            "Delete",
        ),
        (
            Action::Command(BackendCommand::LogOut),
            "Are you sure you want to log out?",
            "Log out",
        ),
        (
            Action::Command(BackendCommand::TerminateAllOtherSessions),
            "Are you sure you want to terminate all other sessions?",
            "Terminate",
        ),
        (Action::CloseOverlay, "Are you sure?", "Continue"),
    ] {
        let vm = before(&mut h, action);
        assert_eq!((vm.text.as_str(), vm.yes), (text, yes));
        assert!(vm.danger);
    }
}
