use std::collections::HashMap;

use tgrs_core::model::{InlineBotResult, InlineQueryResponse, InlineResultKind};

use super::*;
use crate::bridge::AuthPrompt;
use crate::bridge::demo::{
    CHAT_ALICE, CHAT_ARCHIVE, CHAT_DESIGN, CHAT_RUST, load_chat_into_store, seed_store,
};

struct FixedClock(i64);

impl Clock for FixedClock {
    fn now_unix(&self) -> i64 {
        self.0
    }
}

struct Harness {
    session: Session,
    history: HashMap<i64, Vec<MessageEntry>>,
}

impl Harness {
    /// A signed-in session over the demo fixture with Alice's chat loaded.
    fn new() -> Self {
        let store = Arc::new(Store::default());
        let history = seed_store(&store);
        let config = SessionConfig {
            low_memory: false,
            media: MediaSettings {
                auto_download_previews: true,
                ..MediaSettings::default()
            },
        };
        let mut session = Session::new(store, config, Arc::new(FixedClock(1_797_314_400)));
        session.update(Action::Backend(GuiEvent::AuthPrompt(AuthPrompt::Ready)));
        session.update(Action::Backend(GuiEvent::StoreUpdated {
            sidebar: true,
            timeline: true,
        }));
        Self { session, history }
    }

    fn act(&mut self, action: Action) -> Effects {
        self.session.update(action)
    }

    /// What the demo backend does for `OpenChat`.
    fn backend_opens(&mut self, chat_id: i64) -> Effects {
        let store = &self.session.store;
        store.set_open_chat_id_i64(chat_id);
        load_chat_into_store(store, chat_id, &self.history);
        self.act(Action::Backend(GuiEvent::StoreUpdated {
            sidebar: true,
            timeline: true,
        }))
    }
}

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
            GuiCommand::SaveDraft { chat_id: CHAT_ALICE, text },
            GuiCommand::OpenChat(CHAT_DESIGN),
        ] if text == "unsent"
    ));
    assert_eq!(fx.inputs, vec![(Input::Composer, String::new())]);
    assert_eq!(fx.timeline, Some(TimelineChange::Reset { len: 0 }));
    assert!(h.session.timeline.selected.is_empty());
    let fx = h.backend_opens(CHAT_DESIGN);
    assert_eq!(fx.scroll, Some(TimelineScroll::Bottom));
    assert_eq!(h.session.timeline.messages.len(), 1);
}

#[test]
fn stepping_chats_opens_the_next_one() {
    let mut h = Harness::new();
    let fx = h.act(Action::StepChat(1));
    assert!(
        fx.commands
            .iter()
            .any(|c| matches!(c, GuiCommand::OpenChat(CHAT_RUST)))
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
        [GuiCommand::SendMessage { text, reply_to: Some(4), edit_id: None, silent: false }]
            if text == "hello"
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
    let [GuiCommand::CopyText(text)] = fx.commands.as_slice() else {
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
        [GuiCommand::ForwardMessages {
            from_chat_id: CHAT_ALICE,
            to_chat_id: CHAT_RUST,
            message_ids,
            send_copy: true,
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
fn a_jump_to_an_unloaded_message_says_so() {
    let mut h = Harness::new();
    let fx = h.act(Action::JumpTo {
        message_id: 999,
        from: None,
    });
    assert_eq!(fx.scroll, None);
    assert!(h.session.status.as_ref().unwrap().text.contains("#999"));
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
            .any(|c| matches!(c, GuiCommand::OpenChat(CHAT_RUST)))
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
        [GuiCommand::QueryInlineBot { chat_id: CHAT_ALICE, bot_username, query, .. }]
            if bot_username == "gif" && query == "cat"
    ));
    h.act(Action::Backend(GuiEvent::InlineResultsLoaded(
        InlineQueryResponse {
            query_id: 7,
            bot_username: "gif".into(),
            query: "cat".into(),
            results: vec![InlineBotResult {
                id: "r1".into(),
                kind: InlineResultKind::Gif,
                title: String::new(),
                description: String::new(),
                preview: None,
                animation: None,
            }],
            next_offset: String::new(),
        },
    )));
    let fx = h.act(Action::SendInlineResult(0));
    assert!(matches!(
        fx.commands.as_slice(),
        [GuiCommand::SendInlineResult { query_id: 7, result_id, .. }] if result_id == "r1"
    ));
    assert!(h.session.composer.inline_query.is_none());
}

#[test]
fn opening_overlays_loads_their_data() {
    let mut h = Harness::new();
    let fx = h.act(Action::Open(Open::Sessions));
    assert!(matches!(fx.commands.as_slice(), [GuiCommand::LoadSessions]));
    h.act(Action::Backend(GuiEvent::SessionsLoaded(Vec::new())));
    assert!(matches!(h.session.overlay, Overlay::Sessions { .. }));
    let fx = h.act(Action::Open(Open::Profile(CHAT_ALICE)));
    assert!(matches!(
        fx.commands.as_slice(),
        [
            GuiCommand::LoadProfile(CHAT_ALICE),
            GuiCommand::LoadSharedMedia { .. }
        ]
    ));
    let fx = h.act(Action::SetProfileTab(SharedMediaFilter::Links));
    assert!(matches!(
        fx.commands.as_slice(),
        [GuiCommand::LoadSharedMedia {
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
    h.act(Action::Backend(GuiEvent::SharedMediaLoaded {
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
        [GuiCommand::SearchMessages(q)] if q == "gpui"
    ));
    h.act(Action::Open(Open::FindChat));
    h.act(Action::SetOverlayInput("@durov".into()));
    let fx = h.act(Action::SubmitOverlay);
    assert!(matches!(
        fx.commands.as_slice(),
        [GuiCommand::FindUsername(n)] if n == "durov"
    ));
    assert!(h.session.overlay.is_none());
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
    h.act(Action::Dismiss);
    assert!(h.session.menu.is_none() && !h.session.timeline.selected.is_empty());
    h.act(Action::Dismiss);
    assert!(h.session.timeline.selected.is_empty() && h.session.composer.reply_to.is_some());
    h.act(Action::Dismiss);
    assert!(h.session.composer.reply_to.is_none());
    assert!(matches!(h.session.overlay, Overlay::CommandGuide));
    h.act(Action::Dismiss);
    assert!(h.session.overlay.is_none());
}

#[test]
fn chat_ops_close_the_menu_and_send() {
    let mut h = Harness::new();
    h.act(Action::OpenMenu(Menu::Chat { chat_id: CHAT_RUST }));
    let fx = h.act(Action::Chat(ChatOp::ClearHistory(true), CHAT_RUST));
    assert!(matches!(
        fx.commands.as_slice(),
        [GuiCommand::ClearHistory {
            chat_id: CHAT_RUST,
            for_everyone: true
        }]
    ));
    assert!(h.session.menu.is_none());
    h.act(Action::Chat(ChatOp::Report, CHAT_RUST));
    h.act(Action::SetOverlayInput(" spam ".into()));
    let fx = h.act(Action::SubmitReport);
    assert!(matches!(
        fx.commands.as_slice(),
        [GuiCommand::Report { chat_id: CHAT_RUST, message_id: None, comment }] if comment == "spam"
    ));
}

#[test]
fn dropped_files_ask_how_to_send() {
    let mut h = Harness::new();
    h.act(Action::DropFiles(vec!["/a.png".into()]));
    h.act(Action::SetOverlayInput("caption".into()));
    let fx = h.act(Action::SendFilesAs(false));
    assert!(matches!(
        fx.commands.as_slice(),
        [GuiCommand::SendFiles { paths, send_as: SendAs::Files, caption }]
            if *paths == ["/a.png"] && caption == "caption"
    ));
}

#[test]
fn ready_files_are_recorded() {
    let mut h = Harness::new();
    h.act(Action::Backend(GuiEvent::FileReady {
        file_id: 9,
        path: "/f".into(),
    }));
    assert_eq!(
        h.session.media.path(9),
        Some(&std::path::PathBuf::from("/f"))
    );
}
