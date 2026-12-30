use super::*;
use crate::{app::test_support::DemoApp, ui::tests::create_test_app_context};
use crossterm::event::{KeyCode, KeyModifiers};
use tgrs_app::bridge::BackendCommand;

fn create_test_prompt_window() -> PromptWindow {
    PromptWindow::new(create_test_app_context())
}

/// Alice's chat with the cursor in the prompt.
fn writing() -> DemoApp {
    let mut app = DemoApp::in_chat("Alice");
    app.press("i");
    app.sent();
    app
}

/// What is written.
fn text(app: &DemoApp) -> String {
    app.context.session().composer.text.clone()
}

/// The messages sent, without what else was asked.
fn messages(app: &mut DemoApp) -> Vec<BackendCommand> {
    let mut sent = app.sent();
    sent.retain(|command| matches!(command, BackendCommand::SendMessage { .. }));
    sent
}

fn message(text: &str) -> BackendCommand {
    BackendCommand::SendMessage {
        text: text.to_owned(),
        reply_to: None,
        reply_quote: None,
        edit_id: None,
        silent: false,
        link_preview: Default::default(),
    }
}

#[test]
fn wide_chars_wrap_by_display_width() {
    let mut window = create_test_prompt_window();
    let modifiers = Modifiers::from(KeyModifiers::empty());

    window.update(Action::Key(KeyCode::Char('하'), modifiers.clone()));
    window.update(Action::Key(KeyCode::Char('니'), modifiers.clone()));
    window.update(Action::Key(KeyCode::Char('달'), modifiers.clone()));

    // 5 columns inside the borders: two wide characters and the cursor's column
    let (rows, cursor_row, cursor_col) = window.input.rows(5);
    assert_eq!(rows, vec![(0, 0, 2), (0, 2, 3)]);
    assert_eq!((cursor_row, cursor_col), (1, 2));
    // The text itself isn't broken
    assert_eq!(window.input.text_to_string(), "하니달");
}

/// Long text is wrapped on screen only: it's sent as typed, and the prompt grows with it.
#[test]
fn long_text_is_sent_without_the_wrapping() {
    let mut app = writing();
    let long = "the quick brown fox jumps over the lazy dog ".repeat(4);
    app.type_text(&long);
    app.screen();
    let taller = app.context.prompt_extra_rows();
    assert!(taller >= 2, "{taller}");
    app.press("enter");
    assert_eq!(messages(&mut app), [message(long.trim())]);
    app.screen();
    assert_eq!(app.context.prompt_extra_rows(), 0);
}

/// An unfocused prompt only tells its size, it doesn't keep asking for redraws.
#[test]
fn drawing_an_unfocused_prompt_sends_nothing() {
    use ratatui::{Terminal, backend::TestBackend};
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let app_context = create_test_app_context();
    let mut window = PromptWindow::new(Arc::clone(&app_context));
    window.register_action_handler(tx).unwrap();
    window.focus();
    window.update(Action::Paste("one\ntwo\nthree".to_owned()));
    window.unfocus();
    while rx.try_recv().is_ok() {}
    let mut terminal = Terminal::new(TestBackend::new(30, 5)).unwrap();
    for _ in 0..3 {
        terminal
            .draw(|frame| window.draw(frame, frame.area()).unwrap())
            .unwrap();
        app_context.clear_render_flag();
    }
    assert!(rx.try_recv().is_err());
    assert_eq!(app_context.prompt_extra_rows(), 0);
    terminal
        .draw(|frame| window.draw(frame, frame.area()).unwrap())
        .unwrap();
    assert!(
        !app_context.needs_render(),
        "a steady prompt asks for no redraw"
    );
}

#[test]
fn letters_bound_elsewhere_are_text_here() {
    let mut app = writing();
    app.type_text("quit? d");
    assert_eq!(text(&app), "quit? d");
    assert!(!app.context.quit_acquire());
}

#[test]
fn modified_enter_and_ctrl_j_insert_newlines() {
    let mut app = writing();
    app.press("a alt+enter b ctrl+j c shift+enter d ctrl+enter e");
    assert_eq!(text(&app), "a\nb\nc\nd\ne");
    assert!(messages(&mut app).is_empty());
}

#[test]
fn an_empty_prompt_sends_nothing() {
    let mut app = writing();
    app.type_text("  ");
    app.press("enter");
    assert!(messages(&mut app).is_empty());
}

#[test]
fn typing_is_told_for_new_messages_but_not_edits() {
    let mut app = writing();
    app.type_text("h");
    assert!(app.sent().contains(&BackendCommand::Typing));

    let mut app = DemoApp::in_chat("Design");
    app.press("e");
    app.type_text("s");
    assert!(!app.sent().contains(&BackendCommand::Typing));
}

#[test]
fn the_next_message_can_go_without_sound() {
    let mut app = writing();
    app.send(Action::Session(SessionAction::ToggleSilent));
    app.shows(&["without sound"]);
    app.type_text("shh");
    app.press("enter");
    assert!(matches!(
        messages(&mut app)[..],
        [BackendCommand::SendMessage { silent: true, .. }]
    ));
    // One message only
    app.hides("without sound");
}

#[test]
fn an_edit_starts_after_the_text_and_esc_gives_the_draft_back() {
    let mut app = DemoApp::in_chat("Design");
    app.press("i");
    app.type_text("a draft");
    app.press("esc e");
    app.shows(&["Editing message"]);
    app.type_text("!");
    assert!(text(&app).ends_with("tdesktop.!"), "{}", text(&app));
    app.press("esc");
    app.hides("Editing message");
    assert!(messages(&mut app).is_empty());
    app.press("i");
    assert_eq!(text(&app), "a draft");
}

#[test]
fn an_edited_message_is_changed_not_sent_anew() {
    let mut app = DemoApp::in_chat("Design");
    app.press("e");
    app.type_text(" Yes.");
    app.press("enter");
    let sent = messages(&mut app);
    assert!(
        matches!(
            &sent[..],
            [BackendCommand::SendMessage { text, edit_id: Some(_), .. }]
                if text.ends_with("tdesktop. Yes.")
        ),
        "{sent:?}"
    );
}

#[test]
fn a_draft_is_there_again_when_its_chat_is_opened() {
    let mut app = writing();
    app.type_text("for Alice");
    app.open("Design");
    assert_eq!(text(&app), "");
    app.shows(&["Message UI Design Notes"]);
    app.hides("for Alice");
}

#[test]
fn arrows_pick_the_answer_of_an_inline_bot_and_enter_sends_it() {
    let mut app = writing();
    app.type_text("@gif cats");
    app.shows(&["@gif cats ─", "▸ GIF · 480×360"]);
    app.press("down");
    app.shows(&["▸ GIF · 480×270"]);
    app.sent();
    app.press("enter");
    let sent = app.sent();
    assert!(
        sent.iter()
            .any(|c| matches!(c, BackendCommand::SendInlineResult { .. })),
        "{sent:?}"
    );
    assert_eq!(text(&app), "");
}

// Terminals on Windows give a paste as keys (crossterm has no `Paste` there)
#[cfg(not(windows))]
#[test]
fn pasting_the_path_of_a_file_sends_it() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("notes.pdf");
    std::fs::write(&file, "x").unwrap();
    let mut app = writing();
    app.type_text("see ");
    app.event(Event::Paste(file.display().to_string()));
    app.shows(&["notes.pdf"]);
    assert_eq!(app.focused(), Some(ComponentName::SendAs));
    app.sent();
    app.press("enter");
    let sent = app.sent();
    assert!(
        matches!(
            &sent[..],
            [BackendCommand::SendFiles { paths, caption, .. }]
                if caption == "see" && paths.len() == 1
        ),
        "{sent:?}"
    );
}

#[test]
fn the_text_is_written_in_the_editor_and_comes_back() {
    let mut app = writing();
    app.event(Event::Paste("draft\nline".into()));
    app.send(Action::PromptOpenEditor);
    assert_eq!(app.edited, ["draft\nline"]);
    app.send(Action::EditorClosed(Ok("written\nin vim".into())));
    assert_eq!(text(&app), "written\nin vim");
    // Enter sends it as usual
    assert!(messages(&mut app).is_empty());
    app.press("enter");
    assert_eq!(messages(&mut app), [message("written\nin vim")]);
}

#[test]
fn an_edit_and_a_reply_stay_what_they_are_through_the_editor() {
    let mut app = DemoApp::in_chat("Design");
    app.press("E");
    assert_eq!(app.edited.len(), 1);
    app.send(Action::EditorClosed(Ok("fixed".into())));
    app.press("enter");
    assert!(matches!(
        messages(&mut app)[..],
        [BackendCommand::SendMessage {
            edit_id: Some(_),
            ..
        }]
    ));

    app.press("alt+2 R");
    app.send(Action::PromptOpenEditor);
    app.send(Action::EditorClosed(Ok("answer".into())));
    app.press("enter");
    assert!(matches!(
        messages(&mut app)[..],
        [BackendCommand::SendMessage {
            reply_to: Some(_),
            ..
        }]
    ));
}

#[test]
fn a_failed_editor_leaves_the_text() {
    let mut app = writing();
    app.type_text("keep me");
    app.send(Action::EditorClosed(Err("vi exited with 1".into())));
    assert_eq!(text(&app), "keep me");
    app.shows(&["vi exited with 1"]);
}

#[test]
fn up_in_empty_prompt_edits_last_own_message() {
    let mut app = DemoApp::in_chat("Design");
    app.press("i");
    assert!(text(&app).is_empty());
    app.press("up");
    assert!(
        app.context.session().composer.editing.is_some(),
        "Up in an empty prompt should start editing the last own message"
    );
    assert!(
        !text(&app).is_empty(),
        "editing the last own message should populate the prompt"
    );
}

#[test]
fn paste_strips_terminal_escape_sequences_and_control_chars() {
    let mut window = create_test_prompt_window();
    window
        .input
        .paste("hello\x1b]0;pwned\x07\x1b[31mworld\u{009b}2J\x00\x07\r\nline2".to_owned());
    assert_eq!(window.input.text_to_string(), "helloworld\nline2");
}

#[test]
fn send_with_ctrl_enter_swaps_enter_and_ctrl_enter() {
    let mut app = DemoApp::in_chat("Alice");
    app.act(SessionAction::ToggleSendWithCtrlEnter);
    app.press("i");
    app.sent();
    app.type_text("first");
    app.press("enter");
    assert!(
        messages(&mut app).is_empty(),
        "plain Enter must insert newline when send_with_ctrl_enter is enabled"
    );
    app.type_text("second");
    assert_eq!(text(&app), "first\nsecond");
    app.press("ctrl+enter");
    assert_eq!(messages(&mut app), [message("first\nsecond")]);
}
