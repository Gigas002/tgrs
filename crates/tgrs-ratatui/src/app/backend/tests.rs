use std::sync::Arc;

use tgrs_core::model::MessageEntry;

use super::*;

fn sent(ctx: &AppContext) -> Vec<Action> {
    let mut rx = ctx.action_rx();
    std::iter::from_fn(|| rx.try_recv().ok()).collect()
}

fn with_message(id: i64) -> Arc<AppContext> {
    let ctx = AppContext::for_tests();
    ctx.store().open_chat(5);
    ctx.store()
        .open_chat_messages()
        .insert_messages([MessageEntry::plain(
            id,
            tgrs_core::model::TdMessageSender::User(1),
            "hi",
            0,
        )]);
    ctx
}

#[test]
fn a_message_is_sent_as_the_prompt_says() {
    let ctx = AppContext::for_tests();
    ctx.store().set_send_silently(true);
    let reply = TdMessageReplyToMessage {
        chat_id: 0,
        message_id: 3,
    };
    let command = command_for(&ctx, &Action::SendMessage("hi".into(), Some(reply))).unwrap();
    assert!(ends_reply(&command));
    assert!(matches!(
        command,
        BackendCommand::SendMessage {
            reply_to: Some(3),
            edit_id: None,
            silent: true,
            ..
        }
    ));
    // Only the next message is silent
    let next = command_for(&ctx, &Action::SendMessage("hi".into(), None)).unwrap();
    assert!(matches!(
        next,
        BackendCommand::SendMessage { silent: false, .. }
    ));
}

#[test]
fn what_is_only_on_screen_asks_nothing() {
    let ctx = AppContext::for_tests();
    assert!(command_for(&ctx, &Action::HidePrivacy).is_none());
    // Whose profile it is isn't known yet
    assert!(command_for(&ctx, &Action::ShowEditProfile).is_none());
}

#[test]
fn a_jump_targets_only_a_loaded_message_of_the_open_chat() {
    for (chat_id, message_id, target) in [(5, 7, 7), (5, 8, 0), (6, 7, 0)] {
        let ctx = with_message(7);
        handle_event(
            &ctx,
            BackendEvent::JumpToMessage {
                chat_id,
                message_id,
            },
        );
        assert_eq!(ctx.store().jump_target_message_id_i64(), target);
        assert!(sent(&ctx).contains(&Action::JumpCompleted(message_id)));
    }
}

#[test]
fn without_a_file_dialog_the_explorer_opens() {
    let ctx = AppContext::for_tests();
    handle_event(&ctx, BackendEvent::NoFileDialog);
    assert!(ctx.file_dialog_missing.load(Ordering::Acquire));
    assert_eq!(sent(&ctx).last(), Some(&Action::ShowFileUploadExplorer));
}

#[test]
fn a_report_that_is_done_closes_its_popup() {
    let ctx = AppContext::for_tests();
    handle_event(&ctx, BackendEvent::ReportStepped(ReportStep::Done));
    assert_eq!(sent(&ctx), [Action::HideReport]);
}

#[test]
fn a_new_sign_in_is_told_in_the_status_bar() {
    let ctx = AppContext::for_tests();
    let alert = tgrs_core::model::SignInAlert {
        device_model: "Pixel 8".into(),
        location: "Berlin, Germany".into(),
    };
    handle_event(&ctx, BackendEvent::NewSignIn(alert));
    let mut rx = ctx.action_rx();
    assert_eq!(
        rx.try_recv().ok(),
        Some(Action::StatusMessage(
            "New sign-in on Pixel 8 from Berlin, Germany. Not you? Review sessions with space d."
                .into()
        ))
    );
}

#[test]
fn the_reaction_picker_lists_our_reactions_first() {
    use tgrs_core::model::{MessageEntry, Reaction, TdMessageSender};
    let ctx = AppContext::for_tests();
    let reaction = |emoji: &str, chosen| Reaction {
        emoji: emoji.into(),
        count: 1,
        chosen,
    };
    let message = MessageEntry::plain(3, TdMessageSender::User(1), "hi", 0).with_reactions(vec![
        reaction("🔥", false),
        reaction("🎉", true),
        reaction(Reaction::CUSTOM, true),
    ]);
    ctx.store().open_chat_messages().insert_messages([message]);

    let picker = reaction_picker(&ctx, 3, vec!["👍".into(), "🎉".into()]);
    let choice = |emoji: &str, chosen| ReactionChoice {
        emoji: emoji.into(),
        chosen,
    };
    // Custom emoji can't be sent back by their symbol, so they're left out
    assert_eq!(
        picker,
        Action::ShowPicker(PickerKind::Reactions {
            message_id: 3,
            reactions: vec![choice("🎉", true), choice("👍", false)],
        })
    );
}
