//! Each popup of the session as it is used: keys in, the screen and what is asked of the
//! backend out.

use tgrs_app::bridge::BackendCommand;

use crate::{app::test_support::DemoApp, ui::component_name::ComponentName};

fn alice() -> DemoApp {
    DemoApp::in_chat("Alice")
}

#[test]
fn a_message_menu_runs_its_entries_by_key_and_by_enter() {
    let mut app = alice();
    app.press("enter");
    app.shows(&["┌ Message ", "▸ R Reply", "y Copy text", "React 👍"]);
    app.press("y");
    assert!(matches!(app.sent()[..], [BackendCommand::CopyText(_)]));
    assert_eq!(app.focused(), Some(ComponentName::Chat));

    app.press("enter enter");
    assert_eq!(app.focused(), Some(ComponentName::Prompt));
    app.shows(&["Replying to"]);
}

#[test]
fn only_what_a_message_allows_is_offered() {
    let mut app = alice();
    app.press("enter");
    app.hides("Edit");
    app.hides("Open link");
    app.shows(&["! Report"]);
    let mut app = DemoApp::in_chat("Design");
    app.press("enter");
    app.shows(&["e Edit", "E Edit in the external editor"]);
    app.hides("Report");
    app.press("E");
    assert_eq!(
        app.edited,
        ["Night theme palette matches official tdesktop."]
    );
}

#[test]
fn the_mouse_moves_the_highlight_runs_a_row_and_closes_outside() {
    let mut app = alice();
    app.press("enter");
    app.click("Copy text");
    assert!(matches!(app.sent()[..], [BackendCommand::CopyText(_)]));
    app.press("enter");
    app.click("Archived cha");
    assert_eq!(app.focused(), Some(ComponentName::Chat));
    app.hides("┌ Message ┐");
    assert!(app.sent().is_empty());
}

#[test]
fn the_menu_of_a_chat_follows_its_state_and_confirms_leaving() {
    let mut app = DemoApp::in_chat("Linebender");
    app.press("space c");
    app.shows(&["┌ Linebender & GPUI ", "m Mute", "D Leave group"]);
    app.press("D");
    app.shows(&["▸ D Once more to confirm: leave group"]);
    assert!(app.sent().is_empty());
    // Moving on is a change of mind
    app.press("up");
    app.press("D");
    assert!(app.sent().is_empty(), "{}", app.screen());
    app.press("D");
    assert_eq!(app.sent().len(), 1);
}

#[test]
fn a_message_is_forwarded_to_the_chat_typed() {
    let mut app = alice();
    app.press("f");
    app.shows(&[
        "Forward to",
        "Hide sender name",
        "Linebender & GPUI",
        "UI Design Notes",
    ]);
    app.type_text("desi");
    app.hides("Linebender & GPUI  ");
    app.press("tab enter");
    let sent = app.sent();
    assert!(
        matches!(
            &sent[..],
            [BackendCommand::ForwardMessages { message_ids, send_copy: true, .. }]
                if message_ids.len() == 1
        ),
        "{sent:?}\n{}",
        app.screen()
    );
    assert_eq!(app.focused(), Some(ComponentName::Chat));
}

#[test]
fn a_reaction_is_picked_by_its_digit() {
    let mut app = alice();
    app.press("r");
    app.shows(&["▸ 1 "]);
    app.sent();
    app.press("2");
    assert!(matches!(
        app.sent()[..],
        [BackendCommand::SetReaction { .. }]
    ));
    assert_eq!(app.focused(), Some(ComponentName::Chat));
}

#[test]
fn several_links_are_asked_which_one() {
    let mut app = DemoApp::in_chat("Linebender");
    app.press("o");
    app.shows(&[
        "Open a link",
        "▸ 1 https://www.rust-lang.org",
        "  2 https://docs.rs",
    ]);
    app.press("down enter");
    assert_eq!(
        app.sent(),
        [BackendCommand::OpenUrl("https://docs.rs".into())]
    );
    assert_eq!(app.focused(), Some(ComponentName::Chat));
}

#[test]
fn enter_searches_what_was_typed_then_opens_what_is_found() {
    let mut app = alice();
    app.press("alt+r");
    app.type_text("wrap");
    app.sent();
    app.press("enter");
    assert_eq!(app.sent(), [BackendCommand::SearchMessages("wrap".into())]);
    app.shows(&["▸ Notice how short messages"]);
    app.press("enter");
    assert_eq!(app.focused(), Some(ComponentName::Chat));
    app.hides("Search messages");
}

#[test]
fn a_result_of_the_search_everywhere_opens_its_chat_at_the_message() {
    let mut app = alice();
    app.press("space g");
    app.type_text("rust-lang");
    app.press("enter");
    app.shows(&["▸ See https://www.rust-lang.org"]);
    app.press("enter");
    assert_eq!(app.focused(), Some(ComponentName::Chat));
    app.shows(&[
        "Message Linebender & GPUI",
        "│ See https://www.rust-lang.org",
    ]);
    app.hides("Search all chats");
}

#[test]
fn pasted_lines_are_searched_as_one() {
    let mut app = alice();
    app.press("space g");
    app.event(crate::app::event::Event::Paste("two\nlines".into()));
    app.shows(&["› two lines"]);
}

#[test]
fn the_pinned_messages_lead_to_the_chat() {
    let mut app = alice();
    app.press("space p");
    app.shows(&["Hey! Testing"]);
    app.press("enter");
    assert_eq!(app.focused(), Some(ComponentName::Chat));
}

#[test]
fn a_username_is_looked_up_once_it_can_be_one() {
    let mut app = alice();
    app.press("space n");
    app.type_text("no");
    app.sent();
    app.press("enter");
    assert!(app.sent().is_empty());
    app.type_text("body_here");
    app.press("enter");
    assert_eq!(
        app.sent(),
        [BackendCommand::FindUsername("nobody_here".into())]
    );
    assert_eq!(app.focused(), Some(ComponentName::FindChat));
}

#[test]
fn your_profile_is_edited_field_by_field() {
    let mut app = alice();
    app.press("space e");
    app.shows(&["First name", "› Ferris"]);
    app.press("tab");
    app.type_text("Crab");
    app.press("enter");
    let sent = app.sent();
    let Some(BackendCommand::SaveProfile(edit)) = sent
        .iter()
        .find(|c| matches!(c, BackendCommand::SaveProfile(_)))
    else {
        panic!("{sent:?}\n{}", app.screen());
    };
    assert!(format!("{edit:?}").contains("Crab"), "{edit:?}");
}

#[test]
fn a_profile_shows_what_was_shared_by_tab() {
    let mut app = DemoApp::in_chat("Linebender");
    app.press("space i");
    app.shows(&["┌ Linebender & GPUI "]);
    app.sent();
    app.press("tab");
    app.press("tab");
    let sent = app.sent();
    assert!(
        sent.iter()
            .any(|c| matches!(c, BackendCommand::LoadSharedMedia { .. })),
        "{sent:?}\n{}",
        app.screen()
    );
}

#[test]
fn signing_out_a_device_takes_a_second_press() {
    let mut app = alice();
    app.press("space d");
    // This device is left to `tgrs logout`: another one is offered first
    app.shows(&["Active sessions", "▸ tgrs TUI"]);
    app.sent();
    app.press("enter");
    assert!(app.sent().is_empty());
    app.press("enter");
    let sent = app.sent();
    assert!(
        matches!(sent[..], [BackendCommand::TerminateSession { .. }]),
        "{sent:?}"
    );
    // And all others
    app.press("T");
    app.shows(&["Once more to confirm"]);
    assert!(app.sent().is_empty());
    app.press("T");
    assert_eq!(app.sent(), [BackendCommand::TerminateAllOtherSessions]);
}

#[test]
fn settings_are_changed_from_their_popups() {
    let mut app = alice();
    app.press("space N");
    app.shows(&["▸ ☑ Private chats · Notifications  On"]);
    app.sent();
    app.press("enter");
    assert!(matches!(
        app.sent()[..],
        [BackendCommand::SetNotificationOption {
            value: Some(false),
            ..
        }]
    ));
    app.press("esc");
    app.press("space P");
    app.shows(&["Show read date"]);
    app.sent();
    app.press("enter");
    assert_eq!(app.sent().len(), 1, "{}", app.screen());
}

#[test]
fn a_report_asks_for_a_reason_then_the_details() {
    let mut app = alice();
    app.press("!");
    app.shows(&["Report", "▸ 1 "]);
    // Something else has to be told
    app.press("3");
    app.shows(&["› "]);
    app.type_text("scam");
    app.sent();
    app.press("enter");
    let sent = app.sent();
    assert!(
        matches!(&sent[..], [BackendCommand::Report(request)] if request.text == "scam"),
        "{sent:?}"
    );
    app.press("esc");
    assert_eq!(app.focused(), Some(ComponentName::Chat), "{}", app.screen());
}

#[test]
fn pasted_images_are_sent_the_way_asked() {
    let mut app = alice();
    app.press("i");
    app.type_text("look");
    app.backend_says(tgrs_app::bridge::BackendEvent::FilesPicked(vec![
        "/tmp/a.png".into(),
    ]));
    assert_eq!(app.focused(), Some(ComponentName::SendAs));
    app.shows(&["a.png", "› look", "Send as compressed photo"]);
    app.sent();
    app.type_text("!");
    app.press("down enter");
    let sent = app.sent();
    assert!(
        matches!(
            &sent[..],
            [BackendCommand::SendFiles { caption, .. }] if caption == "look!"
        ),
        "{sent:?}"
    );
    assert_eq!(app.focused(), Some(ComponentName::Prompt));
}

#[test]
fn files_not_sent_give_the_text_back() {
    let mut app = alice();
    app.press("i");
    app.type_text("look");
    app.backend_says(tgrs_app::bridge::BackendEvent::FilesPicked(vec![
        "/tmp/a.png".into(),
    ]));
    app.sent();
    app.press("esc");
    assert!(app.sent().is_empty());
    assert_eq!(app.focused(), Some(ComponentName::Prompt));
    app.shows(&["│look"]);
}
