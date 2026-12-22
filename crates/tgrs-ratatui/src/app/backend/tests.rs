use tgrs_app::session::ChatOp;

use super::*;
use crate::app::test_support::DemoApp;

fn updated(sidebar: bool, timeline: bool) -> BackendEvent {
    BackendEvent::StoreUpdated { sidebar, timeline }
}

#[test]
fn updates_in_a_row_become_one_and_the_rest_keeps_its_place() {
    let folded = fold_updates([
        updated(true, false),
        updated(false, true),
        BackendEvent::UnreadCount(2),
        updated(false, false),
        updated(true, false),
    ]);
    assert!(
        matches!(
            folded[..],
            [
                BackendEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true
                },
                BackendEvent::UnreadCount(2),
                BackendEvent::StoreUpdated {
                    sidebar: true,
                    timeline: false
                },
            ]
        ),
        "{folded:?}"
    );
}

#[test]
fn what_the_session_asks_goes_to_the_backend_and_the_screen_in_order() {
    let context = AppContext::for_tests();
    context.store().set_open_chat_id_i64(5);
    let (commands, mut asked) = tokio::sync::mpsc::unbounded_channel();
    context.act(SessionAction::SetComposerText("hi".into()));
    context.act(SessionAction::SendComposer);
    let mut told = Vec::new();
    apply_effects(&context, &commands, &mut |action| told.push(action)).unwrap();
    let asked: Vec<BackendCommand> = std::iter::from_fn(|| asked.try_recv().ok()).collect();
    assert!(matches!(
        asked.last(),
        Some(BackendCommand::SendMessage { text, .. }) if text == "hi"
    ));
    assert_eq!(told[0], Action::SessionChanged);
    let cleared = Action::SetInput(Input::Composer, String::new());
    assert!(told.contains(&cleared), "{told:?}");
    // Nothing is left to do
    told.clear();
    apply_effects(&context, &commands, &mut |action| told.push(action)).unwrap();
    assert!(told.is_empty(), "{told:?}");
}

#[test]
fn an_action_of_the_screen_can_change_the_session_again() {
    let context = AppContext::for_tests();
    let (commands, mut asked) = tokio::sync::mpsc::unbounded_channel();
    context.act(SessionAction::CloseMenu);
    let mut again = true;
    apply_effects(&context, &commands, &mut |_| {
        if std::mem::take(&mut again) {
            context.act(SessionAction::Chat(ChatOp::MovePin(true), 7));
        }
    })
    .unwrap();
    assert!(asked.try_recv().is_ok(), "asked in the same go");
}

#[test]
fn without_a_file_dialog_the_explorer_opens() {
    let mut app = DemoApp::in_chat("Alice");
    app.backend_says(BackendEvent::NoFileDialog);
    assert_eq!(app.focused(), Some(ComponentName::FileUploadExplorer));
    assert!(app.context.file_dialog_missing.load(Ordering::Acquire));
}

#[test]
fn a_new_sign_in_is_told_in_the_status_bar() {
    let mut app = DemoApp::new();
    app.backend_says(BackendEvent::Status("New sign-in: Phone".into(), false));
    app.shows(&["New sign-in: Phone"]);
}
