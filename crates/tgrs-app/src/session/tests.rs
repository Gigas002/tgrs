use tgrs_core::model::{
    FileProgress, InlineBotResult, InlineQueryResponse, InlineResultKind, Media, MediaFile,
    MediaKind, MessageEntry, ReportStep, TdMessageSender, TransferPurpose, TransferState,
};

use super::*;
use crate::bridge::demo::{CHAT_ALICE, CHAT_ARCHIVE, CHAT_DESIGN, CHAT_RUST};
use crate::session::test_support::Harness;

fn chat_ids(s: &Session) -> Vec<i64> {
    s.sidebar.chats.iter().map(|c| c.chat_id).collect()
}

#[test]
fn store_updates_fill_the_sidebar_and_timeline() {
    let h = Harness::new();
    assert_eq!(chat_ids(&h.session), [CHAT_ALICE, CHAT_RUST, CHAT_DESIGN]);
    assert_eq!(h.session.timeline.messages.len(), 5);
    assert!(h.session.auth.is_ready());
}

#[test]
fn folders_and_filter_narrow_the_chat_list() {
    let mut h = Harness::new();
    h.act(Action::ToggleArchiveFolder);
    assert_eq!(chat_ids(&h.session), [CHAT_ARCHIVE]);
    h.act(Action::SetFolder(ChatFolderFilter::All));
    h.act(Action::SetChatFilter("gpui".into()));
    assert_eq!(chat_ids(&h.session), [CHAT_RUST]);
}

#[test]
fn opening_a_chat_saves_the_draft_and_resets_per_chat_state() {
    let mut h = Harness::new();
    h.act(Action::SetComposerText("unsent".into()));
    h.act(Action::ToggleSelect(1));
    let fx = h.act(Action::OpenChat(CHAT_DESIGN));
    assert!(matches!(
        fx.commands.as_slice(),
        [
            BackendCommand::SaveDraft { chat_id: CHAT_ALICE, topic_id: None, text },
            BackendCommand::OpenChat(CHAT_DESIGN),
        ] if text == "unsent"
    ));
    assert_eq!(fx.inputs, vec![(Input::Composer, String::new())]);
    assert_eq!(fx.timeline, Some(TimelineChange::Reset { len: 0 }));
    assert!(h.session.timeline.selected.is_empty());
    let fx = h.backend_opens(CHAT_DESIGN);
    assert_eq!(fx.scroll, Some(TimelineScroll::Bottom));
    assert_eq!(h.session.timeline.messages.len(), 2);
}

#[test]
fn stepping_chats_opens_the_next_one() {
    let mut h = Harness::new();
    let fx = h.act(Action::StepChat(1));
    assert!(
        fx.commands
            .iter()
            .any(|c| matches!(c, BackendCommand::OpenChat(CHAT_RUST)))
    );
}

#[test]
fn sending_takes_reply_and_clears_the_composer() {
    let mut h = Harness::new();
    h.act(Action::Message(MessageOp::Reply, 4));
    assert_eq!(h.session.composer.reply_to.as_ref().map(|r| r.0), Some(4));
    h.act(Action::SetComposerText("  hello ".into()));
    let fx = h.act(Action::SendComposer);
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::SendMessage {
            text,
            reply_to: Some(4),
            reply_quote: None,
            edit_id: None,
            silent: false,
            ..
        }] if text == "hello"
    ));
    assert_eq!(fx.inputs, vec![(Input::Composer, String::new())]);
    assert!(h.session.composer.reply_to.is_none());
}

#[test]
fn up_edits_the_last_own_message() {
    let mut h = Harness::new();
    let fx = h.act(Action::EditLastOwn);
    assert_eq!(h.session.composer.editing, Some(3));
    assert_eq!(fx.inputs, vec![(Input::Composer, "ok".to_owned())]);
    let fx = h.act(Action::CancelReplyEdit);
    assert_eq!(h.session.composer.editing, None);
    assert_eq!(fx.inputs, vec![(Input::Composer, String::new())]);
}

#[test]
fn copying_a_selection_formats_authors() {
    let mut h = Harness::new();
    h.act(Action::ToggleSelect(3));
    h.act(Action::ToggleSelect(4));
    let fx = h.act(Action::CopySelected);
    let [BackendCommand::CopyText(text)] = fx.commands.as_slice() else {
        panic!("{:?}", fx.commands);
    };
    assert_eq!(text.lines().count(), 2);
    assert!(text.lines().all(|l| l.contains(": ")));
    assert!(h.session.timeline.selected.is_empty());
    assert_eq!(h.session.status.as_ref().unwrap().text, "Copied 2 messages");
}

#[test]
fn forwarding_the_selection_opens_the_picker_then_sends() {
    let mut h = Harness::new();
    h.act(Action::ToggleSelect(5));
    h.act(Action::ToggleSelect(1));
    let fx = h.act(Action::ForwardSelected);
    assert_eq!(fx.focus, Some(Input::Overlay));
    h.act(Action::ToggleForwardCopy);
    let fx = h.act(Action::ForwardTo(CHAT_RUST));
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::ForwardMessages {
            from_chat_id: CHAT_ALICE,
            to_chat_id: CHAT_RUST,
            message_ids,
            send_copy: true,
            drop_captions: false,
            topic: None,
            comment: None,
        }] if *message_ids == [1, 5]
    ));
    assert!(h.session.overlay.is_none());
}

#[test]
fn jumps_highlight_and_return() {
    let mut h = Harness::new();
    let fx = h.act(Action::JumpTo {
        message_id: 1,
        from: Some(5),
    });
    let row_of_1 = h.session.timeline.row_of(1).unwrap();
    assert_eq!(fx.scroll, Some(TimelineScroll::Row(row_of_1)));
    assert_eq!(h.session.timeline.highlighted, Some(1));
    let fx = h.act(Action::ScrollDownOrReturn(false));
    let row_of_5 = h.session.timeline.row_of(5).unwrap();
    assert_eq!(fx.scroll, Some(TimelineScroll::Row(row_of_5)));
    let fx = h.act(Action::ScrollDownOrReturn(false));
    assert_eq!(fx.scroll, Some(TimelineScroll::Bottom));
    assert_eq!(h.session.timeline.highlighted, None);
}

#[test]
fn a_jump_into_another_chat_waits_for_its_history() {
    let mut h = Harness::new();
    let fx = h.act(Action::JumpToChatMessage {
        chat_id: CHAT_RUST,
        message_id: 10,
    });
    assert!(
        fx.commands
            .iter()
            .any(|c| matches!(c, BackendCommand::OpenChat(CHAT_RUST)))
    );
    let fx = h.backend_opens(CHAT_RUST);
    assert_eq!(h.session.timeline.highlighted, Some(10));
    assert!(matches!(fx.scroll, Some(TimelineScroll::Row(_))));
    assert_eq!(h.session.timeline.pending_jump, None);
}

#[test]
fn inline_bot_queries_go_out_and_results_send() {
    let mut h = Harness::new();
    let fx = h.act(Action::SetComposerText("@gif cat".into()));
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::Typing, BackendCommand::QueryInlineBot { chat_id: CHAT_ALICE, bot_username, query, .. }]
            if bot_username == "gif" && query == "cat"
    ));
    let fx = h.act(Action::Backend(BackendEvent::InlineResultsLoaded(
        InlineQueryResponse {
            query_id: 7,
            bot_username: "gif".into(),
            query: "cat".into(),
            results: vec![InlineBotResult {
                id: "r1".into(),
                kind: InlineResultKind::Gif,
                title: String::new(),
                description: String::new(),
                preview: Some(MediaFile {
                    id: 70,
                    ..MediaFile::default()
                }),
                animation: None,
            }],
            next_offset: String::new(),
        },
    )));
    assert_eq!(wanted(&fx), [70], "its picture");
    let fx = h.act(Action::SendInlineResult(0));
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::SendInlineResult { query_id: 7, result_id, .. }] if result_id == "r1"
    ));
    assert!(h.session.composer.inline_query.is_none());
}

#[test]
fn opening_overlays_loads_their_data() {
    let mut h = Harness::new();
    let fx = h.act(Action::Open(Open::Sessions));
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::LoadSessions]
    ));
    h.act(Action::Backend(BackendEvent::SessionsLoaded(Vec::new())));
    assert!(matches!(h.session.overlay, Overlay::Sessions { .. }));
    let fx = h.act(Action::Open(Open::Profile(CHAT_ALICE)));
    assert!(matches!(
        fx.commands.as_slice(),
        [
            BackendCommand::LoadProfile(CHAT_ALICE),
            BackendCommand::LoadSharedMedia { .. }
        ]
    ));
    let fx = h.act(Action::SetProfileTab(SharedMediaFilter::Links));
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::LoadSharedMedia {
            filter: SharedMediaFilter::Links,
            from_message_id: 0,
            ..
        }]
    ));
}

#[test]
fn stale_shared_media_is_dropped() {
    let mut h = Harness::new();
    h.act(Action::Open(Open::Profile(CHAT_ALICE)));
    h.act(Action::SetProfileTab(SharedMediaFilter::Links));
    h.act(Action::Backend(BackendEvent::SharedMediaLoaded {
        chat_id: CHAT_ALICE,
        filter: SharedMediaFilter::Photos,
        items: vec![h.session.timeline.messages[0].clone()],
        append: false,
    }));
    let Overlay::Profile { items, loading, .. } = &h.session.overlay else {
        panic!()
    };
    assert!(items.is_empty() && *loading);
}

#[test]
fn overlay_input_submits_searches() {
    let mut h = Harness::new();
    h.act(Action::Open(Open::SearchMessages));
    h.act(Action::SetOverlayInput(" gpui ".into()));
    let fx = h.act(Action::SubmitOverlay);
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::SearchMessages(q)] if q == "gpui"
    ));
}

#[test]
fn dismiss_closes_the_innermost_thing_first() {
    let mut h = Harness::new();
    h.act(Action::Open(Open::CommandGuide));
    h.act(Action::Message(MessageOp::Reply, 4));
    h.act(Action::ToggleSelect(1));
    h.act(Action::OpenMenu(Menu::Chat {
        chat_id: CHAT_ALICE,
    }));
    // 1. Context menu closes first.
    h.act(Action::Dismiss);
    assert!(h.session.menu.is_none() && matches!(h.session.overlay, Overlay::CommandGuide));
    // 2. Visible modal overlay closes before background selection or reply state.
    h.act(Action::Dismiss);
    assert!(h.session.overlay.is_none() && !h.session.timeline.selected.is_empty());
    // 3. Message selection clears next.
    h.act(Action::Dismiss);
    assert!(h.session.timeline.selected.is_empty() && h.session.composer.reply_to.is_some());
    // 4. Composer reply/edit clears last.
    h.act(Action::Dismiss);
    assert!(h.session.composer.reply_to.is_none());
}

#[test]
fn chat_ops_close_the_menu_and_send() {
    let mut h = Harness::new();
    h.act(Action::OpenMenu(Menu::Chat { chat_id: CHAT_RUST }));
    let mute = ChatOp::Run(ChatCommand::ToggleMute);
    let fx = h.act(Action::Chat(mute, CHAT_RUST));
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::Chat {
            command: ChatCommand::ToggleMute,
            chat_id: CHAT_RUST,
        }]
    ));
    assert!(h.session.menu.is_none());
}

#[test]
fn what_cant_be_undone_runs_the_second_time_in_a_row() {
    let mut h = Harness::new();
    let leave = || Action::Confirm {
        key: "leave".into(),
        action: Box::new(Action::Chat(ChatOp::Run(ChatCommand::Remove), CHAT_RUST)),
    };
    assert!(h.act(leave()).commands.is_empty());
    assert!(h.session.is_armed("leave"));
    // Something else in between starts over; what the backend says doesn't
    h.act(Action::CloseMenu);
    assert!(h.act(leave()).commands.is_empty());
    h.act(Action::Backend(BackendEvent::Status("hi".into(), false)));
    assert_eq!(h.act(leave()).commands.len(), 1);
    assert!(!h.session.is_armed("leave"));
}

#[test]
fn a_report_goes_step_by_step() {
    let mut h = Harness::new();
    let sent = |fx: Effects| match fx.commands.as_slice() {
        [BackendCommand::Report(request)] => request.clone(),
        other => panic!("{other:?}"),
    };
    let step = |step| Action::Backend(BackendEvent::ReportStepped(step));
    let report = ChatOp::Run(ChatCommand::Report);
    let first = sent(h.act(Action::Chat(report, CHAT_RUST)));
    assert_eq!((first.chat_id, first.option_id.as_str()), (CHAT_RUST, ""));

    h.act(step(ReportStep::ChooseOption {
        title: "Why?".into(),
        options: Vec::new(),
    }));
    let picked = sent(h.act(Action::PickReportOption("spam".into())));
    assert_eq!(picked.option_id, "spam");

    h.act(step(ReportStep::WriteText {
        option_id: "spam".into(),
        optional: false,
    }));
    assert!(h.act(Action::SubmitOverlay).commands.is_empty());
    h.act(Action::SetOverlayInput(" ads ".into()));
    let written = sent(h.act(Action::SubmitOverlay));
    assert_eq!(
        (written.option_id.as_str(), written.text.as_str()),
        ("spam", "ads")
    );
    h.act(step(ReportStep::Done));
    assert!(h.session.overlay.is_none());
}

#[test]
fn an_answer_for_a_closed_panel_doesnt_open_it() {
    let mut h = Harness::new();
    h.act(Action::Open(Open::Sessions));
    h.act(Action::CloseOverlay);
    h.act(Action::Backend(BackendEvent::SessionsLoaded(Vec::new())));
    assert!(h.session.overlay.is_none());
    h.act(Action::Open(Open::Privacy));
    h.act(Action::Backend(BackendEvent::PanelFailed(Panel::Storage)));
    assert!(!h.session.overlay.is_none());
    h.act(Action::Backend(BackendEvent::PanelFailed(Panel::Privacy)));
    assert!(h.session.overlay.is_none());
}

#[test]
fn a_jump_the_backend_answered_doesnt_ask_again() {
    let mut h = Harness::new();
    h.backend_opens(CHAT_ALICE);
    let jump = Action::JumpTo {
        message_id: 987_654,
        from: None,
    };
    assert!(matches!(
        h.act(jump).commands.as_slice(),
        [BackendCommand::JumpToMessage(987_654)]
    ));
    let fx = h.act(Action::Backend(BackendEvent::JumpToMessage {
        chat_id: CHAT_ALICE,
        message_id: 987_654,
    }));
    assert!(
        !fx.commands
            .iter()
            .any(|c| matches!(c, BackendCommand::JumpToMessage(_)))
    );
    assert_eq!(fx.scroll, None);
    assert_eq!(
        h.session.status.as_ref().unwrap().text,
        "That message is gone"
    );
}

#[test]
fn finding_a_chat_stays_open_until_its_found() {
    let mut h = Harness::new();
    h.act(Action::Open(Open::FindChat));
    h.act(Action::SetOverlayInput("no".into()));
    assert!(h.act(Action::SubmitOverlay).commands.is_empty());
    h.act(Action::SetOverlayInput("@ferris".into()));
    assert!(matches!(
        h.act(Action::SubmitOverlay).commands.as_slice(),
        [BackendCommand::FindUsername(name)] if name == "ferris"
    ));
    h.act(Action::Backend(BackendEvent::FindFailed("nope".into())));
    assert!(matches!(
        &h.session.overlay,
        Overlay::FindChat { lookup: Lookup::Failed(why), .. } if why == "nope"
    ));
    h.act(Action::Backend(BackendEvent::OpenChat(CHAT_RUST)));
    assert!(h.session.overlay.is_none());
}

#[test]
fn reopening_the_open_chat_keeps_it() {
    let mut h = Harness::new();
    h.backend_opens(CHAT_ALICE);
    let fx = h.act(Action::OpenChat(CHAT_ALICE));
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::ViewMessages]
    ));
    assert!(!h.session.timeline.messages.is_empty());
}

#[test]
fn dropped_files_ask_how_to_send() {
    let mut h = Harness::new();
    h.act(Action::DropFiles(vec!["/a.png".into()]));
    h.act(Action::SetOverlayInput("caption".into()));
    let fx = h.act(Action::SendFilesAs(false));
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::SendFiles { paths, send_as: SendAs::Files, caption, .. }]
            if *paths == ["/a.png"] && caption == "caption"
    ));
}

#[test]
fn ready_files_are_recorded() {
    let mut h = Harness::new();
    h.act(Action::Backend(BackendEvent::FileReady {
        file_id: 9,
        path: "/f".into(),
    }));
    assert_eq!(
        h.session.media.path(9),
        Some(&std::path::PathBuf::from("/f"))
    );
}

#[test]
fn the_pinned_strip_cycles_through_pinned_messages() {
    let mut h = Harness::new();
    let fx = h.act(Action::CyclePinned);
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::LoadPinnedMessages]
    ));
    let pinned: Vec<MessageEntry> = [4, 1]
        .iter()
        .map(|&id| h.session.timeline.message(id).unwrap().clone())
        .collect();
    h.session.store.set_open_chat_pinned(pinned);
    h.act(Action::CyclePinned);
    assert_eq!(h.session.timeline.highlighted, Some(4));
    assert_eq!(
        h.session.chat_vm(true).unwrap().pinned.unwrap().message_id,
        1
    );
    h.act(Action::CyclePinned);
    assert_eq!(h.session.timeline.highlighted, Some(1));
}

#[test]
fn unread_messages_are_told_in_the_title() {
    let mut h = Harness::new();
    h.act(Action::Backend(BackendEvent::UnreadCount(3)));
    assert_eq!(h.session.window_title(), "tgrs (3)");
}

#[test]
fn more_chats_are_asked_for_once_per_page() {
    let mut h = Harness::new();
    let mut actions = h.session.chats_shown(0..1);
    let action = actions.next().expect("the list is short");
    let fx = h.act(action);
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::LoadMoreChats(false)]
    ));
    let mut actions = h.session.chats_shown(0..1);
    assert!(!actions.any(|action| matches!(action, Action::LoadMoreChats)));
}

/// The status bar reports a failure.
fn failed(h: &Harness) -> bool {
    h.session.status.as_ref().is_some_and(|s| s.is_error)
}

fn in_rust_chat() -> Harness {
    let mut h = Harness::new();
    h.act(Action::OpenChat(CHAT_RUST));
    h.backend_opens(CHAT_RUST);
    h
}

#[test]
fn several_links_are_picked_from() {
    let mut h = in_rust_chat();
    h.act(Action::Message(MessageOp::OpenLink, 12));
    let d = h.session.drawer_vm().unwrap();
    assert_eq!(d.rows[1].title, "https://docs.rs");
    let fx = h.act(d.rows[1].action.clone().unwrap());
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::OpenUrl(url)] if url == "https://docs.rs"
    ));
    h.act(Action::CloseOverlay);
    h.act(Action::Message(MessageOp::OpenLink, 11));
    assert!(h.session.overlay.is_none());
    assert!(failed(&h));
}

#[test]
fn a_reply_leads_to_its_message_and_back() {
    let mut h = in_rust_chat();
    h.act(Action::Message(MessageOp::GoToReply, 12));
    assert_eq!(h.session.timeline.highlighted, Some(10));
    h.act(Action::ScrollDownOrReturn(false));
    assert_eq!(h.session.timeline.highlighted, Some(12));
    h.act(Action::Message(MessageOp::GoToReply, 11));
    assert!(failed(&h));
}

#[test]
fn only_your_own_messages_are_edited() {
    let mut h = Harness::new();
    h.act(Action::Message(MessageOp::Edit, 1));
    assert!(h.session.composer.editing.is_none() && failed(&h));
    h.act(Action::Message(MessageOp::Edit, 2));
    assert_eq!(h.session.composer.editing, Some(2));
}

#[test]
fn an_edit_gives_back_what_was_being_written() {
    let mut h = Harness::new();
    h.act(Action::SetComposerText("half a tho".into()));
    h.act(Action::Message(MessageOp::Edit, 2));
    assert!(h.session.composer.text.starts_with("Yes!"));
    let fx = h.act(Action::CancelReplyEdit);
    assert_eq!(fx.inputs, [(Input::Composer, "half a tho".to_owned())]);
    h.act(Action::Message(MessageOp::Edit, 2));
    h.act(Action::SetComposerText("Yes.".into()));
    let fx = h.act(Action::SendComposer);
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::SendMessage { edit_id: Some(2), text, .. }] if text == "Yes."
    ));
    assert_eq!(h.session.composer.text, "half a tho");
}

#[test]
fn what_cant_be_forwarded_isnt() {
    let mut h = Harness::new();
    h.session.timeline.messages[0].set_can_be_forwarded(false);
    h.act(Action::Message(MessageOp::Forward, 1));
    assert!(h.session.overlay.is_none() && failed(&h));
}

#[test]
fn files_take_the_written_text_as_their_caption() {
    let mut h = Harness::new();
    h.act(Action::SetComposerText("look".into()));
    h.act(Action::DropFiles(vec!["/a.png".into()]));
    // Another one joins them
    let fx = h.act(Action::DropFiles(vec!["/b.png".into()]));
    assert!(fx.inputs.is_empty());
    let fx = h.act(Action::SendFilesAs(true));
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::SendFiles { paths, caption, .. }] if paths.len() == 2 && caption == "look"
    ));
    assert_eq!(fx.inputs, [(Input::Composer, String::new())]);
}

#[test]
fn a_draft_from_elsewhere_shows_unless_you_were_writing() {
    let mut h = Harness::new();
    let changed = || {
        Action::Backend(BackendEvent::StoreUpdated {
            sidebar: true,
            timeline: false,
        })
    };
    let set = |h: &Harness, text: &str| {
        let mut chats = h.session.store.chats();
        chats.get_mut(&CHAT_ALICE).unwrap().draft = text.to_owned();
    };
    set(&h, "from the phone");
    let fx = h.act(changed());
    assert_eq!(fx.inputs, [(Input::Composer, "from the phone".to_owned())]);
    h.act(Action::SetComposerText("from here".into()));
    set(&h, "again");
    assert!(h.act(changed()).inputs.is_empty());
    assert_eq!(h.session.composer.text, "from here");
}

#[test]
fn a_frontend_that_loads_pictures_itself_is_sent_none() {
    let mut h = Harness::new();
    h.session.config.no_pictures = true;
    let fx = h.act(Action::Backend(BackendEvent::StoreUpdated {
        sidebar: true,
        timeline: true,
    }));
    assert!(fx.commands.is_empty());
}

#[test]
fn silence_is_for_one_message() {
    let mut h = Harness::new();
    h.act(Action::ToggleSilent);
    for silent_now in [true, false] {
        h.act(Action::SetComposerText("psst".into()));
        let fx = h.act(Action::SendComposer);
        assert!(matches!(
            fx.commands.as_slice(),
            [BackendCommand::SendMessage { silent, .. }] if *silent == silent_now
        ));
    }
}

#[test]
fn sticker_sets_keep_their_stickers_and_the_first_one_shows() {
    let mut h = Harness::new();
    let set = |id, stickers| StickerSetEntry {
        id,
        title: format!("Set {id}"),
        size: 1,
        stickers,
    };
    let loaded = |sets| Action::Backend(BackendEvent::StickerSetsLoaded(sets));
    h.act(Action::TogglePicker);
    // Nothing picked: the first set is asked for
    let fx = h.act(loaded(vec![set(7, vec![]), set(8, vec![])]));
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::LoadStickerSet(7)]
    ));
    let sticker = StickerEntry {
        emoji: "🐱".into(),
        ..StickerEntry::default()
    };
    h.act(Action::Backend(BackendEvent::StickerSetLoaded(set(
        7,
        vec![sticker],
    ))));
    // Loaded again: its stickers are still there
    let fx = h.act(loaded(vec![set(8, vec![]), set(7, vec![])]));
    assert!(fx.commands.is_empty());
    let active = h.session.composer.picker.active_set.as_ref().unwrap();
    assert_eq!((active.id, active.stickers.len()), (7, 1));
}

#[test]
fn a_profile_loaded_late_keeps_what_was_typed() {
    let mut h = Harness::new();
    h.act(Action::Open(Open::EditProfile));
    h.act(Action::SetOverlayInput("Rusty".into()));
    let me = h.session.store.me();
    let mut user = h.session.store.users().get(&me).cloned().unwrap();
    user.last_name = "Crab".into();
    h.session.store.users().insert(me, user);
    h.act(Action::Backend(BackendEvent::StoreUpdated {
        sidebar: true,
        timeline: false,
    }));
    let Overlay::EditProfile {
        original, draft, ..
    } = &h.session.overlay
    else {
        panic!("closed");
    };
    assert_eq!(draft.first_name, "Rusty");
    assert_eq!(draft.last_name, "Crab", "not touched, so it is what came");
    assert_eq!(original.last_name, "Crab");
}

#[test]
fn moving_on_forgets_the_confirmation() {
    let mut h = Harness::new();
    let leave = || Session::chat_command(CHAT_DESIGN, ChatCommand::Remove);
    h.act(leave());
    h.act(Action::Disarm);
    assert!(h.act(leave()).commands.is_empty());
    assert_eq!(h.act(leave()).commands.len(), 1);
}

fn press(message_id: i64, clicks: usize, toggle: bool) -> Action {
    Action::MessagePress {
        message_id,
        clicks,
        toggle,
    }
}

#[test]
fn a_double_click_on_a_message_replies() {
    let mut h = Harness::new();
    h.act(press(4, 1, false));
    h.act(Action::MessageRelease);
    let fx = h.act(press(4, 2, false));
    assert_eq!(fx.focus, Some(Input::Composer));
    let reply = h.session.composer.reply_to.as_ref();
    assert_eq!(reply.map(|(id, _)| *id), Some(4));
    assert!(h.session.timeline.selected.is_empty());
}

#[test]
fn ctrl_clicks_and_drags_select_messages() {
    let mut h = Harness::new();
    h.act(press(1, 1, true));
    h.act(Action::MessageRelease);
    // More are picked without Ctrl
    h.act(press(3, 1, false));
    h.act(Action::MessageRelease);
    assert_eq!(h.session.timeline.selected_ids(), [1, 3]);
    h.act(press(3, 1, false));
    h.act(Action::MessageRelease);
    // Not dragging: nothing is pressed
    h.act(Action::MessageDrag(5));
    assert_eq!(h.session.timeline.selected_ids(), [1]);
    h.act(Action::ClearSelection);
    h.act(press(2, 1, false));
    h.act(Action::MessageDrag(4));
    assert_eq!(h.session.timeline.selected_ids(), [2, 3, 4]);
}

#[test]
fn while_messages_are_selected_a_press_selects_instead_of_opening() {
    let mut h = Harness::new();
    let text = |message_id, at| Action::TextPress {
        message_id,
        at,
        clicks: 1,
    };
    // Nothing is selected: the text is, and the picture opens
    h.act(text(1, 0));
    assert!(h.session.timeline.text_selection.is_some());
    h.act(Action::TextRelease);
    let opened = |fx: &Effects| matches!(fx.commands[..], [BackendCommand::OpenMedia(3)]);
    assert!(opened(&h.act(Action::MediaPress(3))));
    assert!(h.session.timeline.selected.is_empty());

    h.act(Action::ToggleSelect(4));
    h.act(text(1, 0));
    assert!(h.session.timeline.text_selection.is_none());
    // On to the message under it with the button down
    h.act(Action::MessageDrag(2));
    h.act(Action::TextRelease);
    h.act(Action::MessageDrag(5));
    assert_eq!(h.session.timeline.selected_ids(), [1, 2, 4]);
    let fx = h.act(Action::MediaPress(3));
    assert!(fx.commands.is_empty(), "{:?}", fx.commands);
    assert_eq!(h.session.timeline.selected_ids(), [1, 2, 3, 4]);
    h.act(Action::MediaPress(3));
    assert_eq!(h.session.timeline.selected_ids(), [1, 2, 4]);
}

#[test]
fn a_link_opens_while_messages_are_selected() {
    let mut h = Harness::new();
    h.act(Action::OpenChat(CHAT_RUST));
    h.backend_opens(CHAT_RUST);
    let look = h.session.config.media_look();
    let messages = &h.session.timeline.messages;
    let links = messages.iter().find_map(|m| {
        let len = text_vm(m, look).text.len();
        let at = (0..len).find(|&at| body_entity_at_byte(m, look, at).is_some())?;
        Some((m.id(), at))
    });
    let (message_id, at) = links.expect("a message with a link");
    h.act(Action::ToggleSelect(1));
    h.act(Action::TextPress {
        message_id,
        at,
        clicks: 1,
    });
    let fx = h.act(Action::TextRelease);
    assert_eq!(fx.commands.len(), 1, "{:?}", fx.commands);
    assert_eq!(h.session.timeline.selected_ids(), [1]);
}

#[test]
fn an_album_is_deleted_as_a_whole() {
    let mut h = Harness::new();
    let sender = TdMessageSender::User(CHAT_ALICE);
    let photo = |id: i64| {
        let media = Media {
            kind: MediaKind::Photo,
            ..Media::default()
        };
        let photo = MessageEntry::with_media(id, sender, media, 1_797_314_000);
        photo.with_media_album_id(Some(7))
    };
    let mut messages = h.session.store.open_chat_messages();
    messages.insert_messages([91, 92, 93].map(photo));
    drop(messages);
    h.act(Action::Backend(BackendEvent::StoreUpdated {
        sidebar: false,
        timeline: true,
    }));
    let deleted = |fx: Effects| match &fx.commands[..] {
        [BackendCommand::DeleteMessages { message_ids, .. }] => message_ids.clone(),
        other => panic!("nothing is deleted: {other:?}"),
    };
    // From its menu, and by a press on it
    h.act(Action::Message(MessageOp::Select, 91));
    assert_eq!(deleted(h.act(Action::DeleteSelected(false))), [91, 92, 93]);
    h.act(press(91, 1, true));
    assert_eq!(deleted(h.act(Action::DeleteSelected(false))), [91, 92, 93]);
}

#[test]
fn a_press_on_what_is_being_loaded_stops_that_where_a_ring_shows_it() {
    let mut h = Harness::new();
    let pdf = Media {
        kind: MediaKind::Document,
        file: MediaFile {
            id: 40,
            size: 1_572_864,
            ..MediaFile::default()
        },
        ..Media::default()
    };
    let sender = TdMessageSender::User(CHAT_ALICE);
    let message = MessageEntry::with_media(91, sender, pdf.clone(), 1_797_314_000);
    let mut messages = h.session.store.open_chat_messages();
    messages.insert_messages([message]);
    drop(messages);
    h.act(Action::Backend(BackendEvent::StoreUpdated {
        sidebar: false,
        timeline: true,
    }));
    let press = |h: &mut Harness| h.act(Action::MediaPress(91)).commands;
    let seen = |h: &Harness| {
        let message = h.session.timeline.message(91).unwrap();
        let media = h.session.message_vm(message, false, true, false).media;
        media.map(|media| (media.loading, media.file.map(|file| file.note)))
    };
    let note = |text: &str| Some(text.to_owned());
    h.session.config.files = Files::Circle;
    h.session.config.amounts = Amounts::Long;
    h.session.config.loading = Loading::Ring;
    assert_eq!(seen(&h), Some((None, note("1.5 MB"))));
    assert!(matches!(press(&mut h)[..], [BackendCommand::OpenMedia(91)]));

    h.session.store.start_transfer(&pdf, TransferPurpose::Open);
    h.session.store.apply_file_progress(&FileProgress {
        file_id: 40,
        downloaded_size: 786_432,
        size: 0,
        expected_size: 0,
        local_path: String::new(),
        is_downloading_completed: false,
    });
    assert_eq!(seen(&h), Some((Some(0.5), note("0.7 / 1.5 MB"))));
    assert_eq!(h.session.loaded(), [(91, 0.5)].into());
    let stopped = press(&mut h);
    assert!(
        matches!(stopped[..], [BackendCommand::CancelTransfer(40)]),
        "{stopped:?}"
    );

    // Where only the list of downloads shows it, a press is no surprise
    h.session.config.loading = Loading::List;
    assert_eq!(seen(&h), Some((None, note("1.5 MB"))));
    assert!(h.session.loaded().is_empty());
    assert!(matches!(press(&mut h)[..], [BackendCommand::OpenMedia(91)]));
    // One that has stopped goes on
    h.session.config.loading = Loading::Ring;
    let store = &h.session.store;
    store.set_transfer_state(40, TransferState::Paused);
    assert_eq!(seen(&h), Some((None, note("1.5 MB"))));
    assert!(matches!(press(&mut h)[..], [BackendCommand::OpenMedia(91)]));
}

/// Regression: what messages say of their files is as old as they are, so one that was downloaded
/// still looked as if it had to be.
#[test]
fn a_file_is_shown_as_here_once_it_is_downloaded() {
    let mut h = Harness::new();
    let pdf = Media {
        kind: MediaKind::Document,
        file: MediaFile {
            id: 40,
            ..MediaFile::default()
        },
        ..Media::default()
    };
    let message = MessageEntry::with_media(91, TdMessageSender::User(CHAT_ALICE), pdf, 0);
    h.session.config.files = Files::Circle;
    let is_here = |h: &Harness| {
        let media = h.session.message_vm(&message, false, true, false).media;
        media.and_then(|media| media.file).unwrap().here
    };
    assert!(!is_here(&h));
    h.session.store.set_files([40], true);
    assert!(is_here(&h));
    h.session.store.set_files([40], false);
    assert!(!is_here(&h));
}

/// The files that are asked for.
fn wanted(fx: &Effects) -> Vec<i32> {
    let commands = fx.commands.iter();
    commands
        .filter_map(|command| match command {
            BackendCommand::EnsureFileDownloaded { file_id, .. } => Some(*file_id),
            _ => None,
        })
        .collect()
}

#[test]
fn pictures_of_older_messages_are_loaded_when_they_are_seen() {
    let mut h = Harness::new();
    let me = TdMessageSender::User(h.session.store.me());
    // Files are numbered like their messages
    let photo = |id: i64| {
        let media = Media {
            kind: MediaKind::Photo,
            preview: Some(MediaFile {
                id: id as i32,
                ..MediaFile::default()
            }),
            ..Media::default()
        };
        MessageEntry::with_media(id, me, media, 1_797_314_000)
    };
    let mut messages = h.session.store.open_chat_messages();
    messages.insert_messages((1001..=1100).map(photo));
    drop(messages);
    let updated = || {
        Action::Backend(BackendEvent::StoreUpdated {
            sidebar: false,
            timeline: true,
        })
    };
    assert_eq!(wanted(&h.act(updated())), (1077..=1100).collect::<Vec<_>>());
    let seen = |h: &Harness, id| {
        let row = h.session.timeline.row_of(id).unwrap();
        h.session.row_shown(row)
    };
    assert!(seen(&h, 1080).is_none(), "it is on its way");
    let action = seen(&h, 1050).expect("it has no picture");
    assert_eq!(wanted(&h.act(action)), (1038..=1062).collect::<Vec<_>>());
    assert!(seen(&h, 1050).is_none());
    h.session.config.media.auto_download_previews = false;
    assert!(seen(&h, 1020).is_none(), "the user doesn't want it");
}

#[test]
fn stickers_and_gifs_that_move_are_loaded_and_played() {
    let mut h = Harness::new();
    let file = |id, size| MediaFile {
        id,
        size,
        ..MediaFile::default()
    };
    let me = TdMessageSender::User(h.session.store.me());
    // Each file is ten more than the still picture of it
    let sent = |id: i32, kind, mime_type: &str, size| {
        let media = Media {
            kind,
            mime_type: mime_type.to_owned(),
            file: file(id + 10, size),
            preview: Some(file(id, 100)),
            ..Media::default()
        };
        MessageEntry::with_media(i64::from(id), me, media, 1_797_314_000)
    };
    let (sticker, gif) = (MediaKind::Sticker, MediaKind::Animation);
    let messages = [
        sent(1001, sticker, "application/x-tgsticker", 9_000),
        sent(1002, sticker, "video/webm", 90_000),
        sent(1003, sticker, "image/webp", 9_000),
        sent(1004, gif, "video/mp4", 900_000),
        sent(1005, gif, "video/mp4", 90_000_000),
        sent(1006, MediaKind::VideoNote, "video/mp4", 900_000),
    ];
    h.session
        .store
        .open_chat_messages()
        .insert_messages(messages.clone());
    h.session.config.media.autoplay = true;
    let updated = || {
        Action::Backend(BackendEvent::StoreUpdated {
            sidebar: false,
            timeline: true,
        })
    };
    let expected = [1001, 1011, 1002, 1012, 1003, 1004, 1014, 1005, 1006];
    assert_eq!(wanted(&h.act(updated())), expected);
    for file_id in expected {
        let path = PathBuf::from(file_id.to_string());
        h.act(Action::Backend(BackendEvent::FileReady { file_id, path }));
    }
    let played = |h: &Harness| {
        let shown = messages.iter().filter_map(|msg| {
            let vm = h.session.message_vm(msg, false, true, true);
            let media = vm.media.unwrap();
            let still = msg.media().unwrap().preview.as_ref().unwrap().id;
            assert_eq!(media.image, Some(PathBuf::from(still.to_string())));
            media.moving
        });
        shown.collect::<Vec<_>>()
    };
    assert_eq!(played(&h), ["1011", "1012", "1014"].map(PathBuf::from));
    h.session.config.media.autoplay = false;
    assert!(played(&h).is_empty());
}

#[test]
fn stickers_to_choose_from_move_too() {
    let mut h = Harness::new();
    h.session.config.media.autoplay = true;
    let file = |id| {
        Some(MediaFile {
            id,
            ..MediaFile::default()
        })
    };
    h.act(Action::TogglePicker);
    let set = StickerSetEntry {
        id: 7,
        title: "Cats".to_owned(),
        size: 1,
        stickers: vec![StickerEntry {
            preview: file(80),
            moving: file(90),
            ..StickerEntry::default()
        }],
    };
    let mut only_name = set.clone();
    only_name.stickers.clear();
    h.act(Action::Backend(BackendEvent::StickerSetsLoaded(vec![
        only_name,
    ])));
    let fx = h.act(Action::Backend(BackendEvent::StickerSetLoaded(set)));
    assert_eq!(wanted(&fx), [80, 90]);
    let path = PathBuf::from("cat.tgs");
    h.act(Action::Backend(BackendEvent::FileReady {
        file_id: 90,
        path: path.clone(),
    }));
    let picker = h.session.composer_vm().picker.unwrap();
    assert_eq!(picker.stickers[0].moving, Some(path));
}

#[test]
fn a_status_goes_away() {
    let mut h = Harness::new();
    assert_eq!(h.session.next_change(), None);
    h.session.set_status("Copied", false);
    assert_eq!(h.session.next_change(), Some(Duration::from_secs(5)));
    h.wait(Duration::from_secs(4));
    assert_eq!(h.session.next_change(), Some(Duration::from_secs(1)));
    // Each has its own time
    h.session.set_status("Pasted", false);
    h.wait(Duration::from_secs(4));
    assert_eq!(h.session.status.as_ref().unwrap().text, "Pasted");
    // What was asked once still waits for the answer
    let confirm = Action::Confirm {
        key: "leave".to_owned(),
        action: Box::new(Action::Disarm),
    };
    h.act(confirm);
    h.wait(Duration::from_secs(1));
    assert!(h.session.status.is_none());
    assert_eq!(h.session.armed.as_deref(), Some("leave"));
    assert_eq!(h.session.next_change(), None);
}

#[test]
fn a_status_stays_as_long_as_the_theme_says() {
    let mut h = Harness::new();
    let mut theme = Theme::default();
    theme.panels.status_time = Duration::from_millis(1500);
    h.session
        .tell_theme(&Change::Theme(Box::new(theme), Vec::new()));
    assert_eq!(h.session.next_change(), Some(Duration::from_millis(1500)));
}

/// What a frontend can't draw isn't told so.
#[test]
fn a_theme_changes_the_parts_that_are_drawn() {
    let file = "base = 'tdesktop'".parse().unwrap();
    let (theme, _) = crate::theme::parse(&file, "".as_ref(), "".as_ref());
    let basic = SessionConfig::default().drawing(&[], &theme);
    let usual = SessionConfig {
        media_max_width: basic.media_max_width,
        group_gap: basic.group_gap,
        status_time: basic.status_time,
        ..SessionConfig::default()
    };
    assert_eq!(basic, usual);

    let signs_in = SessionConfig::default().drawing(&[Part::SignIn], &theme);
    assert_eq!(signs_in.sign_in, theme.sign_in);
    assert_eq!((signs_in.qr, &signs_in.menus), (basic.qr, &basic.menus));
    assert_ne!(
        (signs_in.qr, signs_in.sign_in),
        (theme.qr.style(&theme.tokens), basic.sign_in)
    );

    // Each of them changes something there
    for (at, part) in Part::ALL.iter().enumerate() {
        let one = SessionConfig {
            parts: &[],
            ..SessionConfig::default().drawing(&Part::ALL[at..=at], &theme)
        };
        assert_ne!(one, basic, "{part:?}");
    }
}

#[test]
fn the_status_bar_tells_what_became_of_the_theme() {
    let mut h = Harness::new();
    let mut told = |change| {
        h.session.tell_theme(&change);
        h.session.status.clone().unwrap()
    };
    let theme = |skipped: &[&str]| {
        let skipped = skipped.iter().map(|entry| (*entry).to_owned());
        Change::Theme(Box::default(), skipped.collect())
    };
    let status = told(theme(&[]));
    assert_eq!(
        (status.text.as_str(), status.is_error),
        ("Theme applied", false)
    );
    let status = told(theme(&["[chat] foo is unknown", "[x] is unknown"]));
    assert!(status.is_error);
    assert!(
        status.text.contains("2 entries: [chat] foo"),
        "{}",
        status.text
    );
    let status = told(Change::Broken("no TOML\n  |\n1 | [x".to_owned()));
    assert!(
        status.is_error && status.text.ends_with("no TOML"),
        "{}",
        status.text
    );
    let mut wide = crate::theme::Theme::default();
    wide.chat.media_max_width = 500.0;
    told(Change::Theme(Box::new(wide), Vec::new()));
    assert_eq!(h.session.config.media_max_width, 500.0);
}

#[test]
fn connection_banner_tracks_backend_connection_state() {
    use tgrs_client::ConnectionState;

    let mut h = Harness::new();
    assert_eq!(h.session.connection_banner(), None);

    for (state, expected) in [
        (ConnectionState::WaitingForNetwork, "Waiting for network…"),
        (ConnectionState::ConnectingToProxy, "Connecting to proxy…"),
        (ConnectionState::Connecting, "Connecting…"),
        (ConnectionState::Updating, "Updating…"),
    ] {
        h.act(Action::Backend(BackendEvent::ConnectionState(state)));
        assert_eq!(h.session.connection_banner(), Some(expected));
    }

    h.act(Action::Backend(BackendEvent::ConnectionState(
        ConnectionState::Connected,
    )));
    assert_eq!(h.session.connection_banner(), None);
}

#[test]
fn settings_log_out_requires_confirmation_and_handles_logged_out_event() {
    let mut h = Harness::new();
    h.act(Action::Backend(BackendEvent::AuthPrompt(
        crate::bridge::AuthPrompt::Ready,
    )));
    assert!(h.session.auth.is_ready());

    h.act(Action::Open(Open::Settings(
        super::overlay::SettingsPage::Root,
    )));
    let drawer = h.session.drawer_vm().expect("settings drawer open");
    let logout = drawer
        .rows
        .iter()
        .find(|row| row.title == "Log out")
        .expect("Log out row in Settings");
    let action = logout.action.clone().expect("Log out row has action");
    assert!(matches!(action, Action::Confirm { ref key, .. } if key == "log-out"));

    // First click arms confirmation without sending LogOut.
    let fx = h.act(action.clone());
    assert!(
        !fx.commands
            .iter()
            .any(|c| matches!(c, BackendCommand::LogOut))
    );
    let armed_drawer = h.session.drawer_vm().unwrap();
    let armed_row = armed_drawer
        .rows
        .iter()
        .find(|row| row.title == "Log out")
        .unwrap();
    assert_eq!(armed_row.subtitle, "Once more to confirm");

    // Second click dispatches BackendCommand::LogOut.
    let fx = h.act(action);
    assert!(
        fx.commands
            .iter()
            .any(|c| matches!(c, BackendCommand::LogOut))
    );

    // Backend confirmation closes Settings and returns to unauthenticated state.
    h.act(Action::Backend(BackendEvent::LoggedOut));
    assert!(h.session.overlay.is_none());
    assert!(!h.session.auth.is_ready());
    assert_eq!(
        h.session.status.as_ref().map(|s| s.text.as_str()),
        Some("Signed out")
    );
}

#[test]
fn quote_reply_sends_text_quote_with_utf16_position() {
    let mut h = Harness::new();
    h.act(Action::Message(MessageOp::QuoteReply("world".into()), 4));
    h.act(Action::SetComposerText("agreed".into()));
    let fx = h.act(Action::SendComposer);
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::SendMessage {
            text,
            reply_to: Some(4),
            reply_quote: Some(q),
            edit_id: None,
            silent: false,
            ..
        }] if text == "agreed" && q.text == "world"
    ));
    assert!(h.session.composer.reply_quote.is_none());
}

#[test]
fn forward_picker_supports_drop_captions_comment_and_forum_topic() {
    let mut h = Harness::new();
    h.act(Action::SetComposerText("check this out".into()));
    h.act(Action::Message(MessageOp::Forward, 4));
    h.act(Action::ToggleForwardDropCaptions);
    let fx = h.act(Action::ForwardToTopic {
        chat_id: CHAT_RUST,
        topic_id: 42,
    });
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::ForwardMessages {
            from_chat_id: CHAT_ALICE,
            to_chat_id: CHAT_RUST,
            message_ids,
            send_copy: false,
            drop_captions: true,
            topic: Some(tgrs_core::model::MessageTopicRef::Forum(42)),
            comment: Some(c),
        }] if *message_ids == [4] && c == "check this out"
    ));
}

#[test]
fn pin_prompt_dialog_sends_silent_and_only_for_self_flags() {
    let mut h = Harness::new();
    h.act(Action::Message(MessageOp::PinPrompt, 4));
    assert!(matches!(
        h.session.overlay,
        Overlay::PinConfirm {
            message_id: 4,
            silent: false,
            only_for_self: false,
            ..
        }
    ));
    h.act(Action::TogglePinSilent);
    h.act(Action::TogglePinOnlyForSelf);
    let fx = h.act(Action::ConfirmPin);
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::PinMessage {
            chat_id: CHAT_ALICE,
            message_id: 4,
            pin: true,
            silent: true,
            only_for_self: true,
        }]
    ));
    assert!(h.session.overlay.is_none());
}

#[test]
fn replace_media_routes_next_picked_file_to_edit_message_media() {
    use tgrs_core::model::{Media, MediaFile, MediaKind, MessageEntry, TdMessageSender};

    let mut h = Harness::new();
    let media = Media {
        kind: MediaKind::Photo,
        file: MediaFile {
            id: 50,
            local_path: String::new(),
            is_downloaded: false,
            size: 100,
        },
        file_name: "old.jpg".into(),
        mime_type: "image/jpeg".into(),
        duration_secs: 0,
        width: 100,
        height: 100,
        minithumbnail: None,
        preview: None,
        thumbnail: None,
        ..Media::default()
    };
    let own_media =
        MessageEntry::with_media(99, TdMessageSender::User(h.session.store.me()), media, 1000);
    h.session.timeline.messages.push(own_media);
    let idx = h.session.timeline.messages.len() - 1;
    h.session.timeline.index.insert(99, idx);

    let fx = h.act(Action::Message(MessageOp::ReplaceMedia, 99));
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::PickFiles]
    ));

    let fx = h.act(Action::Backend(BackendEvent::FilesPicked(vec![
        "/tmp/new.png".into(),
    ])));
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::ReplaceMessageMedia {
            chat_id: CHAT_ALICE,
            message_id: 99,
            path,
            send_as: tgrs_client::SendAs::Photos,
            ..
        }] if path == "/tmp/new.png"
    ));

    // Context-menu CopyFilename / CopyImage / ShowInFolder dispatch expected backend commands.
    let fx = h.act(Action::Message(MessageOp::CopyFilename, 99));
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::CopyText(name)] if name == "old.jpg"
    ));
    let fx = h.act(Action::Message(MessageOp::CopyImage, 99));
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::CopyImage(99)]
    ));
    let fx = h.act(Action::Message(MessageOp::ShowInFolder, 99));
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::ShowInFolder(99)]
    ));
}

#[test]
fn search_filters_parse_sender_and_date_and_unread_reactions_jump() {
    let mut h = Harness::new();
    h.act(Action::Open(Open::SearchMessages));
    h.act(Action::SetOverlayInput(
        "from:Alice after:2026-12-01 hello".into(),
    ));
    let fx = h.act(Action::SubmitOverlay);
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::SearchMessagesFiltered { query, filter }]
            if query == "hello" && filter.min_date.is_some()
    ));

    // Unread reactions corner counter + jump button.
    h.session
        .store
        .chats()
        .get_mut(&CHAT_ALICE)
        .unwrap()
        .unread_reaction_count = 3;
    let vm = h.session.chat_vm(true).unwrap();
    assert_eq!(vm.corner.reactions, 3);
    let fx = h.act(Action::JumpNextUnreadReaction);
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::JumpNextUnreadReaction(CHAT_ALICE)]
    ));

    // MRU chat switching (Ctrl+Tab) and edge jumps (Ctrl+Alt+Home/End).
    h.act(Action::OpenChat(CHAT_ALICE));
    h.act(Action::OpenChat(CHAT_RUST));
    h.session.store.open_chat(CHAT_RUST);
    let fx = h.act(Action::StepMruChat(true));
    assert!(
        fx.commands
            .iter()
            .any(|c| matches!(c, BackendCommand::OpenChat(CHAT_ALICE)))
    );

    // Ctrl+Q sets fx.quit.
    assert!(h.act(Action::Quit).quit);
}

#[test]
fn composer_autocomplete_link_preview_send_shortcut_and_send_as_polish_work() {
    let mut h = Harness::new();

    // Autocomplete emoji shortcode + step + accept.
    h.act(Action::SetComposerText("nice :roc".into()));
    let vm = h.session.composer_vm();
    assert!(vm.autocomplete.is_some());
    h.act(Action::AcceptAutocomplete(Some(0)));
    assert_eq!(h.session.composer.text, "nice 🚀 ");

    // URL detection enables link preview toggles and passes LinkPreviewOptions on send.
    h.act(Action::SetComposerText("see https://rust-lang.org".into()));
    assert!(h.session.composer_vm().link_preview.is_some());
    h.act(Action::ToggleLinkPreviewDisabled);
    h.act(Action::ToggleLinkPreviewAbove);
    h.act(Action::ToggleLinkPreviewSmall);
    let fx = h.act(Action::SendComposer);
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::SendMessage { link_preview, .. }]
            if link_preview.is_disabled
                && link_preview.show_above_text
                && link_preview.prefer_small_media
    ));

    // Configurable Ctrl+Enter send shortcut toggle.
    assert!(!h.session.send_with_ctrl_enter());
    h.act(Action::ToggleSendWithCtrlEnter);
    assert!(h.session.send_with_ctrl_enter());

    // SendAsPrompt spoiler toggle and album reorder.
    h.act(Action::DropFiles(vec![
        "/tmp/a.jpg".into(),
        "/tmp/b.jpg".into(),
    ]));
    h.act(Action::ToggleSendAsSpoiler);
    h.act(Action::MoveSendAsItem {
        index: 1,
        delta: -1,
    });
    let fx = h.act(Action::SendFilesAs(true));
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::SendFiles { paths, has_spoiler: true, .. }]
            if paths == &vec!["/tmp/b.jpg".to_owned(), "/tmp/a.jpg".to_owned()]
    ));
}

#[cfg(feature = "timed-ttl")]
#[test]
fn timed_ttl_feature_wires_mute_auto_delete_account_ttl_and_seen_by() {
    let mut h = Harness::new();

    // Chat TimedMute & AutoDelete pickers.
    h.act(Action::Chat(ChatOp::TimedMute, CHAT_ALICE));
    let d = h.session.drawer_vm().unwrap();
    assert_eq!(d.rows.len(), 5);
    let fx = h.act(d.rows[0].action.clone().unwrap());
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::MuteChatFor {
            chat_id: CHAT_ALICE,
            duration_secs: 3_600,
        }]
    ));

    h.act(Action::Chat(ChatOp::AutoDelete, CHAT_ALICE));
    let d = h.session.drawer_vm().unwrap();
    assert_eq!(d.rows.len(), 4);
    let fx = h.act(d.rows[1].action.clone().unwrap());
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::SetChatAutoDelete {
            chat_id: CHAT_ALICE,
            ttl_secs: 86_400,
        }]
    ));

    // Global TTL & Account Self-Destruct settings.
    let fx = h.act(Action::Open(Open::TtlSettings));
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::LoadTtlSettings]
    ));
    h.act(Action::Backend(BackendEvent::TtlSettingsLoaded {
        default_auto_delete_secs: 86_400,
        account_ttl_days: 365,
    }));
    let d = h.session.drawer_vm().unwrap();
    assert_eq!(d.rows.len(), 10);

    // Message Seen-By list.
    let fx = h.act(Action::Message(MessageOp::SeenBy, 3));
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::LoadReadParticipants {
            chat_id: CHAT_ALICE,
            message_id: 3,
        }]
    ));
    h.act(Action::Backend(BackendEvent::ReadParticipantsLoaded {
        chat_id: CHAT_ALICE,
        message_id: 3,
        participants: vec![tgrs_core::model::ReadParticipant {
            user_id: CHAT_ALICE,
            read_date: 1_797_314_500,
        }],
    }));
    let d = h.session.drawer_vm().unwrap();
    assert_eq!(d.rows.len(), 1);
}

#[cfg(feature = "contacts")]
#[test]
fn contacts_book_filters_adds_shares_and_binds_ctrl_j() {
    let mut h = Harness::new();

    // Ctrl+J opens the Contacts modal.
    assert_eq!(
        crate::session::shortcuts::shortcut("ctrl-j"),
        Some(Action::Open(Open::Contacts))
    );
    let fx = h.act(Action::Open(Open::Contacts));
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::LoadContacts]
    ));

    h.act(Action::Backend(BackendEvent::ContactsLoaded(vec![
        tgrs_core::model::ContactRecord {
            user_id: CHAT_ALICE,
            first_name: "Alice".to_owned(),
            last_name: "Smith".to_owned(),
            phone_number: "+15550101".to_owned(),
            username: "alice".to_owned(),
            is_online: true,
        },
        tgrs_core::model::ContactRecord {
            user_id: 999,
            first_name: "Bob".to_owned(),
            last_name: String::new(),
            phone_number: "+15550202".to_owned(),
            username: "bob".to_owned(),
            is_online: false,
        },
    ])));

    let d = h.session.drawer_vm().unwrap();
    assert_eq!(d.rows.len(), 2);

    // Filter down to Alice.
    h.act(Action::SetOverlayInput("alice".to_owned()));
    let d = h.session.drawer_vm().unwrap();
    assert_eq!(d.rows.len(), 1);
    assert_eq!(d.rows[0].title, "Alice Smith");
    // Side button 0 shares the contact card into the open chat.
    let fx = h.act(d.rows[0].sides[0].action.clone());
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::ShareContact {
            chat_id: CHAT_ALICE,
            ..
        }]
    ));

    // Add Contact overlay parses "First Last +phone" and sends AddContact.
    h.act(Action::Open(Open::AddContact));
    h.act(Action::SetOverlayInput(
        "Carol Danvers +15550303".to_owned(),
    ));
    let fx = h.act(Action::SubmitOverlay);
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::AddContact {
            user_id: 0,
            phone,
            first_name,
            last_name,
        }] if phone == "+15550303" && first_name == "Carol" && last_name == "Danvers"
    ));
}

#[cfg(feature = "scheduled-messages")]
#[test]
fn scheduled_messages_prompt_list_and_local_stash_work() {
    let mut h = Harness::new();

    // Schedule prompt parses "+15m" and emits SendScheduledMessage.
    h.act(Action::SetComposerText("Deploy at 10:15".to_owned()));
    h.act(Action::Open(Open::SchedulePrompt));
    h.act(Action::SetOverlayInput("+15m".to_owned()));
    let fx = h.act(Action::SubmitOverlay);
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::SendScheduledMessage {
            chat_id: CHAT_ALICE,
            text,
            spec: tgrs_core::model::ScheduleSpec::At(_),
        }] if text == "Deploy at 10:15"
    ));
    assert!(h.session.composer.text.is_empty());

    // ScheduledMessages drawer lists items with Send now & Delete side buttons.
    let fx = h.act(Action::Open(Open::ScheduledMessages));
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::LoadScheduledMessages(CHAT_ALICE)]
    ));
    h.act(Action::Backend(BackendEvent::ScheduledMessagesLoaded {
        chat_id: CHAT_ALICE,
        messages: vec![tgrs_core::model::ScheduledMessageEntry {
            message: MessageEntry::plain(
                77,
                TdMessageSender::User(crate::bridge::demo::ME_ID),
                "Queued note",
                tgrs_core::model::SEND_WHEN_ONLINE,
            ),
            schedule_date: tgrs_core::model::SEND_WHEN_ONLINE,
        }],
    }));
    let d = h.session.drawer_vm().unwrap();
    assert_eq!(d.rows.len(), 1);
    let fx = h.act(d.rows[0].sides[0].action.clone());
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::SendScheduledNow {
            chat_id: CHAT_ALICE,
            message_ids,
        }] if message_ids == &[77]
    ));

    // Ctrl+S stashes composer text locally and restores it from the Stash drawer.
    assert_eq!(
        crate::session::shortcuts::shortcut("ctrl-s"),
        Some(Action::StashComposer)
    );
    h.act(Action::SetComposerText("Draft to stash".to_owned()));
    h.act(Action::StashComposer);
    assert!(h.session.composer.text.is_empty());
    h.act(Action::Open(Open::Stash));
    let d = h.session.drawer_vm().unwrap();
    assert_eq!(d.rows.len(), 1);
    h.act(d.rows[0].action.clone().unwrap());
    assert_eq!(h.session.composer.text, "Draft to stash");
}

#[cfg(feature = "bot-keyboards")]
#[test]
fn bot_inline_keyboards_callbacks_reply_keyboard_and_start_work() {
    use crate::{session::view_model::message::button_mark, theme::chat::BotButtons};
    use tgrs_assets::Icon;
    use tgrs_core::model::{CallbackAnswer, InlineButton, InlineButtonAction, ReplyMarkup};
    let mut h = Harness::new();

    // Attach an inline keyboard to message 4 and verify MessageVm exposes it.
    let kb_msg = MessageEntry::plain(
        900,
        TdMessageSender::User(CHAT_ALICE),
        "Pick an option",
        1_700_000_000,
    )
    .with_reply_markup(Some(ReplyMarkup::InlineKeyboard(vec![vec![
        InlineButton {
            text: "Approve".to_owned(),
            action: InlineButtonAction::Callback(b"approve:1".to_vec()),
        },
        InlineButton {
            text: "Copy".to_owned(),
            action: InlineButtonAction::CopyText("CODE123".to_owned()),
        },
        InlineButton {
            text: "Open".to_owned(),
            action: InlineButtonAction::Url("https://telegram.org".to_owned()),
        },
    ]])));
    let last_msg = h.session.message_vm(&kb_msg, false, true, false);
    assert_eq!(last_msg.inline_keyboard[0].len(), 3);
    assert!(last_msg.has_buttons_inside() && last_msg.has_more_under_media());
    h.session.config.bot_buttons = BotButtons::Wide;
    let below = h.session.message_vm(&kb_msg, false, true, false);
    assert!(below.buttons_below && !below.has_buttons_inside());
    assert!(!last_msg.buttons_below);
    let marks = below.inline_keyboard[0]
        .iter()
        .map(|b| button_mark(&b.action));
    let expected = [None, Some(Icon::ButtonCopy), Some(Icon::ButtonLink)];
    assert!(marks.eq(expected));
    h.session.timeline.messages.push(kb_msg);

    // Pressing Callback emits PressBotCallback and BotCallbackAnswered shows status + opens URL.
    let fx = h.act(Action::PressInlineButton {
        message_id: 900,
        action: InlineButtonAction::Callback(b"approve:1".to_vec()),
    });
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::PressBotCallback {
            chat_id: CHAT_ALICE,
            message_id: 900,
            data,
        }] if data == b"approve:1"
    ));
    let fx = h.act(Action::Backend(BackendEvent::BotCallbackAnswered(
        CallbackAnswer {
            message: Some("Approved!".to_owned()),
            alert: false,
            url: Some("https://example.com".to_owned()),
        },
    )));
    assert_eq!(h.session.status.as_ref().unwrap().text, "Approved!");
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::OpenUrl(u)] if u == "https://example.com"
    ));

    // Pressing CopyText copies to clipboard.
    let fx = h.act(Action::PressInlineButton {
        message_id: 900,
        action: InlineButtonAction::CopyText("CODE123".to_owned()),
    });
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::CopyText(t)] if t == "CODE123"
    ));

    // One-time ReplyKeyboard appears in ComposerVm and dismisses after pressing a button.
    let rkb_msg = MessageEntry::plain(
        901,
        TdMessageSender::User(CHAT_ALICE),
        "Choose reply",
        1_700_000_010,
    )
    .with_reply_markup(Some(ReplyMarkup::ReplyKeyboard {
        rows: vec![vec!["Yes".to_owned(), "No".to_owned()]],
        one_time: true,
        placeholder: String::new(),
    }));
    h.session.timeline.messages.push(rkb_msg);
    assert_eq!(
        h.session.composer_vm().reply_keyboard,
        Some(vec![vec!["Yes".to_owned(), "No".to_owned()]])
    );
    let fx = h.act(Action::SendReplyKeyboardButton("Yes".to_owned()));
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::SendMessage { text, .. }] if text == "Yes"
    ));
    assert!(h.session.composer_vm().reply_keyboard.is_none());

    // BotStart sends /start.
    let fx = h.act(Action::BotStart);
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::SendMessage { text, .. }] if text == "/start"
    ));
}

#[cfg(feature = "extended-profile")]
#[test]
fn extended_profile_web_sessions_qr_birthday_accent_and_phone_mask_work() {
    let mut h = Harness::new();

    // Web sessions drawer loads, lists, and disconnects.
    let fx = h.act(Action::Open(Open::WebSessions));
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::LoadWebSessions]
    ));
    h.act(Action::Backend(BackendEvent::WebSessionsLoaded(vec![
        tgrs_core::model::WebAuthorization {
            hash: 99,
            domain: "fragment.com".to_owned(),
            browser: "Firefox".to_owned(),
            platform: "Linux".to_owned(),
            region: "JP".to_owned(),
            date_active: 1_700_000_000,
        },
    ])));
    let d = h.session.drawer_vm().unwrap();
    assert_eq!(d.rows.len(), 1);
    let fx = h.act(d.rows[0].sides[0].action.clone());
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::DisconnectWebSession(99)]
    ));

    // The profile's QR code is of the link under the heading, and goes with it.
    h.act(Action::Open(Open::ProfileQr(CHAT_ALICE)));
    let d = h.session.drawer_vm().unwrap();
    assert_eq!(d.qr.unwrap().link(), d.subtitle);
    h.act(Action::CloseOverlay);
    assert_eq!(h.session.qr(), None);

    // Extended profile editor parses birthday and dispatches UpdateBirthday.
    h.act(Action::Open(Open::ExtendedProfileEditor));
    h.act(Action::SetOverlayInput("15.08.1994".to_owned()));
    let fx = h.act(Action::SubmitOverlay);
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::UpdateBirthday(Some(b))] if b.day == 15 && b.month == 8 && b.year == Some(1994)
    ));

    // Hide phone number toggle flips state.
    assert!(!h.session.hide_phone_number);
    h.act(Action::ToggleHidePhoneNumber);
    assert!(h.session.hide_phone_number);
}

#[cfg(feature = "tdesktop-theme")]
#[test]
fn cloud_themes_editor_and_tdesktop_theme_import_export_work() {
    let mut h = Harness::new();

    // Open CloudThemes loads themes and shows import/export + theme rows.
    let fx = h.act(Action::Open(Open::CloudThemes));
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::LoadCloudThemes]
    ));
    h.act(Action::Backend(BackendEvent::CloudThemesLoaded(vec![
        tgrs_core::model::CloudTheme {
            id: 7,
            access_hash: 77,
            slug: "ocean".to_owned(),
            title: "Ocean".to_owned(),
            accent_color: 0x0052_88c1,
            is_default: false,
            is_dark: true,
        },
    ])));
    let d = h.session.drawer_vm().unwrap();
    // 2 rows for import/export + 1 cloud theme row.
    assert_eq!(d.rows.len(), 3);
    // Clicking the cloud theme installs it.
    let fx = h.act(d.rows[2].action.clone().unwrap());
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::InstallCloudTheme {
            id: 7,
            access_hash: 77,
            is_dark: true,
        }]
    ));

    // CloudThemeEditor creates a new theme from "Title #accent #out dark".
    h.act(Action::Open(Open::CloudThemeEditor(None)));
    h.act(Action::SetOverlayInput(
        "Midnight #5288c1 #2b5278 dark".to_owned(),
    ));
    let fx = h.act(Action::SubmitOverlay);
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::CreateCloudTheme(draft)]
            if draft.title == "Midnight"
                && draft.accent_color == 0x0052_88c1
                && draft.out_color == 0x002b_5278
                && draft.is_dark
    ));

    // CloudThemeEditor updates an existing theme.
    h.act(Action::Open(Open::CloudThemeEditor(Some((
        7,
        77,
        "Ocean #5288c1 dark".to_owned(),
    )))));
    h.act(Action::SetOverlayInput("Ocean v2 #6ab3f3 dark".to_owned()));
    let fx = h.act(Action::SubmitOverlay);
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::UpdateCloudTheme {
            id: 7,
            access_hash: 77,
            draft,
        }] if draft.title == "Ocean v2" && draft.accent_color == 0x006a_b3f3
    ));

    // ImportTdesktopTheme submits ImportTdesktopTheme command and closes the overlay
    // instead of leaving an unloaded spinner behind.
    h.act(Action::Open(Open::ImportTdesktopTheme));
    h.act(Action::SetOverlayInput(
        "/tmp/custom.tdesktop-theme".to_owned(),
    ));
    let fx = h.act(Action::SubmitOverlay);
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::ImportTdesktopTheme(p)] if p == "/tmp/custom.tdesktop-theme"
    ));
    assert!(h.session.drawer_vm().is_none());
}

#[test]
fn dismiss_closes_overlay_before_composer_and_logged_out_wipes_session_state() {
    let mut h = Harness::new();
    h.act(Action::Message(MessageOp::Reply, 1));
    h.act(Action::Open(Open::SearchMessages));
    assert!(h.session.drawer_vm().is_some());
    assert_eq!(
        h.session.composer.reply_to.as_ref().map(|(id, _)| *id),
        Some(1)
    );

    // First Esc closes the visible overlay, keeping the background reply state intact.
    h.act(Action::Dismiss);
    assert!(h.session.drawer_vm().is_none());
    assert_eq!(
        h.session.composer.reply_to.as_ref().map(|(id, _)| *id),
        Some(1)
    );

    // Logging out wipes timeline, sidebar, composer, and unread counters.
    h.act(Action::Backend(BackendEvent::UnreadCount(5)));
    h.act(Action::Backend(BackendEvent::LoggedOut));
    assert!(h.session.timeline.messages.is_empty());
    assert!(h.session.sidebar.chats.is_empty());
    assert!(h.session.composer.reply_to.is_none());
    assert_eq!(h.session.unread, 0);
}

#[test]
fn the_chat_is_covered_by_what_is_opened_over_it() {
    let mut h = Harness::new();
    assert!(!h.session.is_chat_covered());

    h.act(Action::Open(Open::SearchMessages));
    assert!(h.session.is_chat_covered(), "a panel");
    h.act(Action::Dismiss);
    assert!(!h.session.is_chat_covered());

    h.act(Action::TogglePicker);
    assert!(h.session.is_chat_covered(), "what stickers are chosen from");
    h.act(Action::TogglePicker);
    assert!(!h.session.is_chat_covered());

    h.act(Action::SetComposerText("@gif cat".into()));
    assert!(h.session.is_chat_covered(), "the results of a bot");
}
