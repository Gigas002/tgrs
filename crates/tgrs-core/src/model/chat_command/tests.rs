use super::*;

fn chat(kind: ChatKind) -> ChatState {
    ChatState {
        kind,
        can_clear_history: true,
        ..ChatState::default()
    }
}

#[test]
fn labels_follow_the_chats_state() {
    let mut state = chat(ChatKind::Channel);
    assert_eq!(ChatCommand::Remove.label(&state), "leave channel");
    assert_eq!(ChatCommand::Remove.done_label(&state), "left");
    assert_eq!(ChatCommand::ToggleMute.done_label(&state), "muted");
    state.is_muted = true;
    assert_eq!(ChatCommand::ToggleMute.label(&state), "unmute");
    assert_eq!(
        ChatCommand::Remove.label(&chat(ChatKind::Private)),
        "delete chat"
    );
}

#[test]
fn what_doesnt_apply_says_why() {
    let why = |command: ChatCommand, kind| command.unavailable(&chat(kind));
    assert_eq!(
        why(ChatCommand::ToggleBlock, ChatKind::Group),
        Some("not a person")
    );
    assert_eq!(why(ChatCommand::ToggleBlock, ChatKind::Private), None);
    assert_eq!(
        why(ChatCommand::Report, ChatKind::Saved),
        Some("saved messages")
    );
    assert_eq!(
        why(ChatCommand::ClearHistoryForEveryone, ChatKind::Private),
        Some("only for you here")
    );
}

#[test]
fn only_what_cant_be_undone_is_confirmed() {
    let confirmed: Vec<_> = ChatCommand::ALL
        .into_iter()
        .filter(|c| c.needs_confirmation())
        .collect();
    assert_eq!(
        confirmed,
        [
            ChatCommand::ClearHistory,
            ChatCommand::ClearHistoryForEveryone,
            ChatCommand::Remove
        ]
    );
}
