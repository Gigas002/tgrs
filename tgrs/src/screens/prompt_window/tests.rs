use super::*;
use crate::ui::tests::create_test_app_context;
use crossterm::event::KeyModifiers;
use libtgrs::client::SendAs;
use tokio::sync::mpsc::unbounded_channel;

fn create_test_prompt_window() -> PromptWindow {
    let app_context = create_test_app_context();
    let mut window = PromptWindow::new(app_context);
    window.read_clipboard = || Err("No clipboard in tests.".to_owned());
    window
}

#[test]
fn reply_message_action_sets_reply_mode() {
    let mut window = create_test_prompt_window();
    let (tx, _rx) = unbounded_channel();
    window.register_action_handler(tx).unwrap();
    window.update(Action::ReplyMessage(42, "hello".to_string()));
    assert!(matches!(window.current_mode(), Mode::Reply(42)));
}

#[test]
fn reply_title_handles_multibyte_preview_at_byte_cutoff() {
    let preview = "й".repeat(21);
    assert_eq!(
        PromptWindow::reply_title(&preview),
        format!("Replying to: {preview}")
    );

    let long_preview = "й".repeat(41);
    assert_eq!(
        PromptWindow::reply_title(&long_preview),
        format!("Replying to: {}...", "й".repeat(39))
    );
}

#[test]
fn edit_message_action_sets_edit_mode() {
    let mut window = create_test_prompt_window();
    let (tx, _rx) = unbounded_channel();
    window.register_action_handler(tx).unwrap();
    window.update(Action::EditMessage(10, "edit me".to_string()));
    assert!(matches!(window.current_mode(), Mode::Edit(10)));
}

#[test]
fn esc_in_reply_mode_cancels_to_normal() {
    let mut window = create_test_prompt_window();
    let (tx, mut rx) = unbounded_channel();
    window.register_action_handler(tx).unwrap();
    window.update(Action::ReplyMessage(1, "preview".to_string()));
    assert!(matches!(window.current_mode(), Mode::Reply(1)));
    let modifiers = Modifiers::from(KeyModifiers::empty());
    window.update(Action::Key(KeyCode::Esc, modifiers));
    assert!(matches!(window.current_mode(), Mode::Normal));
    // Should have sent HideChatWindowReply and FocusComponent(Chat)
    let _ = rx.try_recv();
    let _ = rx.try_recv();
}

#[test]
fn esc_in_edit_mode_cancels_to_normal() {
    let mut window = create_test_prompt_window();
    let (tx, mut rx) = unbounded_channel();
    window.register_action_handler(tx).unwrap();
    window.update(Action::EditMessage(2, "text".to_string()));
    assert!(matches!(window.current_mode(), Mode::Edit(2)));
    let modifiers = Modifiers::from(KeyModifiers::empty());
    window.update(Action::Key(KeyCode::Esc, modifiers));
    assert!(matches!(window.current_mode(), Mode::Normal));
    let _ = rx.try_recv();
    let _ = rx.try_recv();
}

#[test]
fn normal_mode_unchanged_after_esc() {
    let mut window = create_test_prompt_window();
    let (tx, _rx) = unbounded_channel();
    window.register_action_handler(tx).unwrap();
    assert!(matches!(window.current_mode(), Mode::Normal));
    let modifiers = Modifiers::from(KeyModifiers::empty());
    window.update(Action::Key(KeyCode::Esc, modifiers));
    assert!(matches!(window.current_mode(), Mode::Normal));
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

/// Long text is wrapped on screen only: it's sent as typed, and the prompt
/// grows with it.
#[test]
fn long_text_is_sent_without_the_wrapping() {
    use ratatui::{Terminal, backend::TestBackend};
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let app_context = create_test_app_context();
    let mut window = PromptWindow::new(Arc::clone(&app_context));
    window.register_action_handler(tx).unwrap();
    window.focus();
    let mut terminal = Terminal::new(TestBackend::new(12, 6)).unwrap();
    let modifiers = Modifiers::from(KeyModifiers::empty());
    let typed = "the quick brown fox jumps";
    for c in typed.chars() {
        window.update(Action::Key(KeyCode::Char(c), modifiers.clone()));
        terminal
            .draw(|frame| window.draw(frame, frame.area()).unwrap())
            .unwrap();
    }
    // 10 columns inside the borders, 9 of text a row: 3 rows
    assert_eq!(app_context.prompt_extra_rows(), 2);
    let screen: String = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|cell| cell.symbol())
        .collect();
    assert!(screen.contains("the quick"), "{screen}");

    window.update(Action::PromptSendMessage);
    while rx.try_recv().is_ok() {}
    let mut sent_rx = app_context.action_rx();
    let sent = std::iter::from_fn(|| sent_rx.try_recv().ok()).find_map(|action| match action {
        Action::SendMessage(text, _) => Some(text),
        _ => None,
    });
    assert_eq!(sent.as_deref(), Some(typed));
    drop(sent_rx);
    terminal
        .draw(|frame| window.draw(frame, frame.area()).unwrap())
        .unwrap();
    assert_eq!(app_context.prompt_extra_rows(), 0);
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
fn letter_q_is_inserted_as_text() {
    let mut window = create_test_prompt_window();
    let modifiers = Modifiers::from(KeyModifiers::empty());
    window.update(Action::Key(KeyCode::Char('q'), modifiers));

    assert_eq!(window.input.text.len(), 1);
    assert_eq!(
        window.input.text[0]
            .iter()
            .map(|cell| cell.c)
            .collect::<String>(),
        "q"
    );
}
#[test]
fn enter_sends_the_current_text() {
    use crate::settings::ActionBinding;

    let app_context = create_test_app_context();
    let event = Event::Key(KeyCode::Enter, KeyModifiers::NONE);
    let send_action = match app_context
        .keymap_config()
        .get_map_of(Some(ComponentName::Prompt))
        .get(&event)
    {
        Some(ActionBinding::Single { action, .. }) => action.clone(),
        binding => panic!("expected enter prompt binding, got {binding:?}"),
    };
    assert_eq!(send_action, Action::PromptSendMessage);

    let mut window = PromptWindow::new(Arc::clone(&app_context));
    let (action_tx, _action_rx) = unbounded_channel();
    window.register_action_handler(action_tx).unwrap();
    let modifiers = Modifiers::from(KeyModifiers::empty());
    window.update(Action::Key(KeyCode::Char('h'), modifiers.clone()));
    window.update(Action::Key(KeyCode::Char('i'), modifiers));
    window.update(send_action);

    let mut rx = app_context.action_rx();
    let sent = std::iter::from_fn(|| rx.try_recv().ok())
        .find(|action| matches!(action, Action::SendMessage(..)));
    assert_eq!(sent, Some(Action::SendMessage("hi".into(), None)));
}

fn typed(window: &PromptWindow) -> String {
    window
        .input
        .text
        .iter()
        .map(|line| line.iter().map(|cell| cell.c).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn modified_enter_and_ctrl_j_insert_newlines() {
    use crate::app::event::Event;
    use crate::settings::ActionBinding;
    let mut window = create_test_prompt_window();
    let (tx, _rx) = unbounded_channel();
    window.register_action_handler(tx).unwrap();
    let keymap = window.app_context.keymap_config();
    for modifiers in [
        KeyModifiers::ALT,
        KeyModifiers::SHIFT,
        KeyModifiers::CONTROL,
    ] {
        // Not bound, so the key reaches the prompt
        let binding = keymap
            .get_map_of(Some(ComponentName::Prompt))
            .get(&Event::Key(KeyCode::Enter, modifiers));
        assert!(
            !matches!(binding, Some(ActionBinding::Single { .. })),
            "{modifiers:?}"
        );
    }
    let none = Modifiers::from(KeyModifiers::NONE);
    window.update(Action::Key(KeyCode::Char('a'), none.clone()));
    window.update(Action::Key(
        KeyCode::Enter,
        Modifiers::from(KeyModifiers::ALT),
    ));
    window.update(Action::Key(KeyCode::Char('b'), none.clone()));
    window.update(Action::Key(
        KeyCode::Char('j'),
        Modifiers::from(KeyModifiers::CONTROL),
    ));
    window.update(Action::Key(KeyCode::Char('c'), none));
    assert_eq!(typed(&window), "a\nb\nc");
}

#[test]
fn an_empty_prompt_sends_nothing() {
    let app_context = create_test_app_context();
    let mut window = PromptWindow::new(Arc::clone(&app_context));
    let (tx, _rx) = unbounded_channel();
    window.register_action_handler(tx).unwrap();
    window.update(Action::Key(
        KeyCode::Char(' '),
        Modifiers::from(KeyModifiers::NONE),
    ));
    window.update(Action::PromptSendMessage);
    let mut rx = app_context.action_rx();
    let sent: Vec<Action> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    assert!(
        !sent
            .iter()
            .any(|action| matches!(action, Action::SendMessage(..))),
        "{sent:?}"
    );
}

#[test]
fn a_reply_sent_elsewhere_ends_reply_mode() {
    let mut window = create_test_prompt_window();
    window.update(Action::ReplyMessage(42, "hello".to_string()));
    // A sticker answered the message
    window.update(Action::HideChatWindowReply);
    assert!(matches!(window.current_mode(), Mode::Normal));
}

mod drafts {
    use super::*;
    use libtgrs::model::TopicEntry;
    use ratatui::{Terminal, backend::TestBackend};
    use tokio::sync::mpsc::UnboundedReceiver;

    /// A prompt in chat 5 with topics 3 and 4, drafts as given, topic 3 open.
    fn prompt_in_forum(draft_3: &str) -> (PromptWindow, UnboundedReceiver<Action>) {
        let app_context = create_test_app_context();
        let store = app_context.store();
        store.set_open_chat_id_i64(5);
        set_drafts(&app_context, draft_3, "");
        store.set_open_topic_id(Some(3));
        let mut window = PromptWindow::new(Arc::clone(&app_context));
        let (tx, rx) = unbounded_channel();
        window.register_action_handler(tx).unwrap();
        (window, rx)
    }

    /// The drafts of topics 3 and 4 as TDLib last sent them.
    fn set_drafts(app_context: &AppContext, draft_3: &str, draft_4: &str) {
        let topic = |topic_id, draft: &str| TopicEntry {
            chat_id: 5,
            topic_id,
            draft: draft.to_owned(),
            ..TopicEntry::default()
        };
        app_context
            .store()
            .set_open_chat_topics(vec![topic(3, draft_3), topic(4, draft_4)]);
    }

    fn draw(window: &mut PromptWindow) {
        let mut terminal = Terminal::new(TestBackend::new(40, 5)).unwrap();
        terminal
            .draw(|frame| window.draw(frame, frame.area()).unwrap())
            .unwrap();
    }

    fn type_text(window: &mut PromptWindow, text: &str) {
        for c in text.chars() {
            window.update(Action::Key(
                KeyCode::Char(c),
                Modifiers::from(KeyModifiers::empty()),
            ));
        }
    }

    fn saves(rx: &mut UnboundedReceiver<Action>) -> Vec<Action> {
        std::iter::from_fn(|| rx.try_recv().ok())
            .filter(|action| matches!(action, Action::SaveDraft(..)))
            .collect()
    }

    #[test]
    fn switching_topics_saves_one_draft_and_loads_the_other() {
        let (mut window, mut rx) = prompt_in_forum("hello");
        draw(&mut window);
        assert_eq!(typed(&window), "hello");
        type_text(&mut window, "!");
        assert_eq!(typed(&window), "hello!", "typed at the end of the draft");

        window.app_context.store().set_open_topic_id(Some(4));
        draw(&mut window);
        assert_eq!(
            saves(&mut rx),
            [Action::SaveDraft(5, Some(3), "hello!".into())]
        );
        assert_eq!(typed(&window), "");

        // Nothing written in topic 4: nothing to save
        window.app_context.store().set_open_topic_id(Some(3));
        draw(&mut window);
        assert!(saves(&mut rx).is_empty());
    }

    #[test]
    fn a_draft_changed_elsewhere_is_loaded_unless_edited_here() {
        let (mut window, mut rx) = prompt_in_forum("a");
        draw(&mut window);
        set_drafts(&window.app_context, "from phone", "");
        draw(&mut window);
        assert_eq!(typed(&window), "from phone");

        type_text(&mut window, "!");
        set_drafts(&window.app_context, "newer", "");
        draw(&mut window);
        assert_eq!(typed(&window), "from phone!", "what's typed here wins");
        assert!(saves(&mut rx).is_empty());
    }

    #[test]
    fn leaving_the_prompt_saves_an_edited_draft_once() {
        let (mut window, mut rx) = prompt_in_forum("");
        draw(&mut window);
        window.unfocus();
        assert!(saves(&mut rx).is_empty(), "nothing written");
        type_text(&mut window, "later");
        window.unfocus();
        window.unfocus();
        assert_eq!(
            saves(&mut rx),
            [Action::SaveDraft(5, Some(3), "later".into())]
        );
    }

    #[test]
    fn an_edited_message_is_not_a_draft_and_the_draft_comes_back() {
        let (mut window, mut rx) = prompt_in_forum("keep me");
        draw(&mut window);

        // Leaving an edit cancels it
        window.update(Action::EditMessage(1, "old text".into()));
        window.unfocus();
        assert!(matches!(window.current_mode(), Mode::Normal));
        assert_eq!(typed(&window), "keep me");

        // Esc cancels it too
        window.update(Action::EditMessage(1, "old text".into()));
        window.update(Action::Key(
            KeyCode::Esc,
            Modifiers::from(KeyModifiers::empty()),
        ));
        assert_eq!(typed(&window), "keep me");

        // Sending it brings the draft back
        window.update(Action::EditMessage(1, "old text".into()));
        type_text(&mut window, "!");
        window.update(Action::PromptSendMessage);
        assert_eq!(typed(&window), "keep me");
        assert!(saves(&mut rx).is_empty());
    }

    #[test]
    fn cancelling_a_reply_keeps_what_was_written() {
        let (mut window, _rx) = prompt_in_forum("");
        draw(&mut window);
        window.update(Action::ReplyMessage(1, "preview".into()));
        type_text(&mut window, "an answer");
        window.update(Action::Key(
            KeyCode::Esc,
            Modifiers::from(KeyModifiers::empty()),
        ));
        assert!(matches!(window.current_mode(), Mode::Normal));
        assert_eq!(typed(&window), "an answer");
    }
}

mod captions {
    use super::*;
    use crate::ui::tests::create_mock_media_message;

    fn prompt() -> (PromptWindow, tokio::sync::mpsc::UnboundedReceiver<Action>) {
        let mut window = create_test_prompt_window();
        let (tx, rx) = unbounded_channel();
        window.register_action_handler(tx).unwrap();
        (window, rx)
    }

    fn sent_files(rx: &mut tokio::sync::mpsc::UnboundedReceiver<Action>) -> Vec<Action> {
        std::iter::from_fn(|| rx.try_recv().ok())
            .filter(|action| matches!(action, Action::SendFile(..)))
            .collect()
    }

    fn type_text(window: &mut PromptWindow, text: &str) {
        for c in text.chars() {
            window.update(Action::Key(
                KeyCode::Char(c),
                Modifiers::from(KeyModifiers::empty()),
            ));
        }
    }

    #[test]
    fn a_picked_file_takes_the_text_as_its_caption() {
        let (mut window, mut rx) = prompt();
        type_text(&mut window, " holiday photos ");
        window.update(Action::UploadFile("/tmp/a.jpg".into()));
        // An image: asked how to send it first
        assert!(sent_files(&mut rx).is_empty());
        window.update(Action::SendAsChosen(SendAs::Photos));
        assert_eq!(
            sent_files(&mut rx),
            [Action::SendFile(
                "/tmp/a.jpg".into(),
                "holiday photos".into(),
                None,
                SendAs::Photos
            )]
        );
        assert_eq!(typed(&window), "");

        // Without text there's no caption
        window.update(Action::UploadFile("/tmp/b.zip".into()));
        assert_eq!(
            sent_files(&mut rx),
            [Action::SendFile(
                "/tmp/b.zip".into(),
                String::new(),
                None,
                SendAs::Files
            )]
        );
    }

    #[test]
    fn a_file_picked_while_replying_is_the_reply() {
        let (mut window, mut rx) = prompt();
        window.update(Action::ReplyMessage(42, "question".into()));
        type_text(&mut window, "here");
        window.update(Action::UploadFile("/tmp/a.pdf".into()));
        assert_eq!(
            sent_files(&mut rx),
            [Action::SendFile(
                "/tmp/a.pdf".into(),
                "here".into(),
                Some(TdMessageReplyToMessage {
                    chat_id: 0,
                    message_id: 42
                }),
                SendAs::Files
            )]
        );
        assert!(matches!(window.current_mode(), Mode::Normal));
    }

    #[test]
    fn an_edit_in_progress_isn_t_a_caption() {
        let (mut window, mut rx) = prompt();
        window.update(Action::EditMessage(10, "fixed text".into()));
        window.update(Action::UploadFile("/tmp/a.pdf".into()));
        assert_eq!(
            sent_files(&mut rx),
            [Action::SendFile(
                "/tmp/a.pdf".into(),
                String::new(),
                None,
                SendAs::Files
            )]
        );
        assert_eq!(typed(&window), "fixed text");
        assert!(matches!(window.current_mode(), Mode::Edit(10)));
    }

    #[test]
    fn a_caption_can_be_edited_away() {
        let (mut window, _rx) = prompt();
        // Sending goes through the app's channel
        let app_context = Arc::clone(&window.app_context);
        let mut rx = app_context.action_rx();
        window
            .app_context
            .store()
            .open_chat_messages()
            .insert_messages([create_mock_media_message(10, "a.zip")]);
        window.update(Action::EditMessage(10, String::new()));
        window.update(Action::PromptSendMessage);
        let edits: Vec<Action> = std::iter::from_fn(|| rx.try_recv().ok())
            .filter(|action| matches!(action, Action::SendMessageEdited(..)))
            .collect();
        assert_eq!(edits, [Action::SendMessageEdited(10, String::new())]);

        // A text message can't be emptied
        window.update(Action::EditMessage(11, String::new()));
        window.update(Action::PromptSendMessage);
        assert!(
            std::iter::from_fn(|| rx.try_recv().ok())
                .all(|action| !matches!(action, Action::SendMessageEdited(..)))
        );
    }
}

mod attachments {
    use super::*;
    use std::path::PathBuf;

    fn prompt() -> (PromptWindow, tokio::sync::mpsc::UnboundedReceiver<Action>) {
        let mut window = create_test_prompt_window();
        let (tx, rx) = unbounded_channel();
        window.register_action_handler(tx).unwrap();
        (window, rx)
    }

    fn sent_files(rx: &mut tokio::sync::mpsc::UnboundedReceiver<Action>) -> Vec<Action> {
        std::iter::from_fn(|| rx.try_recv().ok())
            .filter(|action| matches!(action, Action::SendFile(..) | Action::SendAlbum(..)))
            .collect()
    }

    fn file(dir: &tempfile::TempDir, name: &str) -> PathBuf {
        let path = dir.path().join(name);
        std::fs::write(&path, b"x").unwrap();
        path
    }

    fn esc() -> Action {
        Action::Key(KeyCode::Esc, Modifiers::from(KeyModifiers::empty()))
    }

    #[test]
    fn dropped_files_are_attached_and_sent_with_the_caption() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (file(&dir, "a.jpg"), file(&dir, "b.pdf"));
        let (mut window, mut rx) = prompt();
        window.update(Action::Paste(format!("{} {}", a.display(), b.display())));
        assert_eq!(typed(&window), "", "not typed");
        assert_eq!(window.attachments, [a.clone(), b.clone()]);
        window.update(Action::Paste("look".into()));
        assert_eq!(typed(&window), "look");

        window.update(Action::PromptSendMessage);
        assert_eq!(asked(&mut rx), [Action::ShowSendAs(1, 1)]);
        window.update(Action::SendAsChosen(SendAs::Files));
        assert_eq!(
            sent_files(&mut rx),
            [Action::SendAlbum(
                vec![a.display().to_string(), b.display().to_string()],
                "look".into(),
                None,
                SendAs::Files
            )]
        );
        assert!(window.attachments.is_empty());
        assert_eq!(typed(&window), "");
    }

    #[test]
    fn a_picked_file_joins_the_attached_ones_in_an_album() {
        let (mut window, mut rx) = prompt();
        window.update(Action::AttachFile("/tmp/a.jpg".into()));
        window.update(Action::AttachFile("/tmp/b.jpg".into()));
        assert_eq!(window.attachments.len(), 2);
        window.update(Action::ReplyMessage(42, "q".into()));
        window.update(Action::UploadFile("/tmp/c.jpg".into()));
        window.update(Action::SendAsChosen(SendAs::Photos));
        assert_eq!(
            sent_files(&mut rx),
            [Action::SendAlbum(
                vec![
                    "/tmp/a.jpg".into(),
                    "/tmp/b.jpg".into(),
                    "/tmp/c.jpg".into()
                ],
                String::new(),
                Some(TdMessageReplyToMessage {
                    chat_id: 0,
                    message_id: 42
                }),
                SendAs::Photos
            )]
        );
        assert!(window.attachments.is_empty());
    }

    #[test]
    fn a_jpeg_xl_can_be_sent_as_a_photo_with_the_feature() {
        let dir = tempfile::tempdir().unwrap();
        let jxl = file(&dir, "shot.jxl");
        let (mut window, mut rx) = prompt();
        window.update(Action::Paste(jxl.display().to_string()));
        window.update(Action::PromptSendMessage);
        let actions: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok())
            .filter(|a| matches!(a, Action::ShowSendAs(..) | Action::SendFile(..)))
            .collect();
        let want = if cfg!(feature = "jxl") {
            Action::ShowSendAs(1, 0)
        } else {
            // Without a converter it can only go as a file: nothing to ask.
            Action::SendFile(
                jxl.display().to_string(),
                String::new(),
                None,
                SendAs::Files,
            )
        };
        assert_eq!(actions, [want]);
    }

    fn asked(rx: &mut tokio::sync::mpsc::UnboundedReceiver<Action>) -> Vec<Action> {
        std::iter::from_fn(|| rx.try_recv().ok())
            .filter(|action| matches!(action, Action::ShowSendAs(..)))
            .collect()
    }

    #[test]
    fn files_picked_in_the_dialog_join_the_attached_ones() {
        let (mut window, mut rx) = prompt();
        window.update(Action::AttachFile("/tmp/a.pdf".into()));
        window.update(Action::Paste("docs".into()));
        window.update(Action::UploadFiles(vec![
            "/tmp/b.txt".into(),
            "/tmp/c.zip".into(),
        ]));
        assert_eq!(
            sent_files(&mut rx),
            [Action::SendAlbum(
                vec![
                    "/tmp/a.pdf".into(),
                    "/tmp/b.txt".into(),
                    "/tmp/c.zip".into()
                ],
                "docs".into(),
                None,
                SendAs::Files
            )]
        );
        assert!(window.attachments.is_empty());
        assert_eq!(typed(&window), "");
    }

    #[test]
    fn files_without_images_are_sent_without_asking() {
        let (mut window, mut rx) = prompt();
        window.update(Action::AttachFile("/tmp/a.pdf".into()));
        window.update(Action::UploadFile("/tmp/b.gif".into()));
        let actions: Vec<Action> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
        assert!(!actions.iter().any(|a| matches!(a, Action::ShowSendAs(..))));
        assert!(actions.contains(&Action::SendAlbum(
            vec!["/tmp/a.pdf".into(), "/tmp/b.gif".into()],
            String::new(),
            None,
            SendAs::Files
        )));
    }

    #[test]
    fn the_reply_and_caption_survive_the_question() {
        let (mut window, mut rx) = prompt();
        window.update(Action::ReplyMessage(42, "q".into()));
        window.update(Action::Paste("look".into()));
        window.update(Action::UploadFile("/tmp/a.png".into()));
        assert_eq!(asked(&mut rx), [Action::ShowSendAs(1, 0)]);
        // The question takes the focus, which ends the reply mode
        window.focus();
        window.unfocus();
        assert!(matches!(window.current_mode(), Mode::Normal));
        assert_eq!(typed(&window), "look", "not sent yet");
        window.update(Action::SendAsChosen(SendAs::Photos));
        assert_eq!(
            sent_files(&mut rx),
            [Action::SendFile(
                "/tmp/a.png".into(),
                "look".into(),
                Some(TdMessageReplyToMessage {
                    chat_id: 0,
                    message_id: 42
                }),
                SendAs::Photos
            )]
        );
        assert_eq!(typed(&window), "");
    }

    #[test]
    fn not_sending_attaches_the_files_again() {
        let (mut window, mut rx) = prompt();
        window.update(Action::ReplyMessage(42, "q".into()));
        window.update(Action::Paste("look".into()));
        window.update(Action::AttachFile("/tmp/a.png".into()));
        window.update(Action::PromptSendMessage);
        assert_eq!(asked(&mut rx), [Action::ShowSendAs(1, 0)]);
        assert!(window.attachments.is_empty());
        window.unfocus();
        window.update(Action::HideSendAs);
        assert!(sent_files(&mut rx).is_empty());
        assert_eq!(window.attachments, [PathBuf::from("/tmp/a.png")]);
        assert_eq!(typed(&window), "look");
        assert!(matches!(window.current_mode(), Mode::Reply(42)));
        // A late answer sends nothing
        window.update(Action::SendAsChosen(SendAs::Files));
        assert!(sent_files(&mut rx).is_empty());
    }

    #[test]
    fn attaching_while_editing_is_refused() {
        let (mut window, mut rx) = prompt();
        window.update(Action::EditMessage(10, "text".into()));
        window.update(Action::AttachFile("/tmp/a.jpg".into()));
        assert!(window.attachments.is_empty());
        assert!(
            std::iter::from_fn(|| rx.try_recv().ok()).any(|action| matches!(
                action,
                Action::StatusMessage(ref m) if m.contains("Finish editing")
            ))
        );
    }

    #[test]
    fn esc_turns_attached_files_back_into_text() {
        let dir = tempfile::tempdir().unwrap();
        let spaced = file(&dir, "my photo.png");
        let (mut window, mut rx) = prompt();
        window.update(Action::Paste(format!("'{}'", spaced.display())));
        assert_eq!(window.attachments.len(), 1);
        window.update(esc());
        assert!(window.attachments.is_empty());
        assert_eq!(typed(&window), format!("'{}'", spaced.display()));
        // Pasting that text again attaches the same file
        assert_eq!(
            crate::screens::attachment::dropped_files(&typed(&window)),
            Some(vec![spaced])
        );
        window.update(Action::PromptSendMessage);
        assert!(sent_files(&mut rx).is_empty());
    }

    #[test]
    fn nothing_is_attached_while_editing() {
        let dir = tempfile::tempdir().unwrap();
        let a = file(&dir, "a.jpg");
        let (mut window, _rx) = prompt();
        window.update(Action::EditMessage(10, String::new()));
        window.update(Action::Paste(a.display().to_string()));
        assert!(window.attachments.is_empty());
        assert_eq!(typed(&window), a.display().to_string());
    }

    #[test]
    fn the_title_names_the_attached_files() {
        let dir = tempfile::tempdir().unwrap();
        let a = file(&dir, "a.jpg");
        let (mut window, _rx) = prompt();
        window.focus();
        window.update(Action::Paste(a.display().to_string()));
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 4)).unwrap();
        terminal
            .draw(|frame| window.draw(frame, frame.area()).unwrap())
            .unwrap();
        let screen: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        assert!(screen.contains("a.jpg"), "{screen}");
        assert!(screen.contains("enter sends"), "{screen}");
    }

    #[test]
    fn pasted_files_are_attached() {
        let (mut window, _rx) = prompt();
        window.read_clipboard = || Ok(vec![PathBuf::from("/a.jxl"), PathBuf::from("/b.pdf")]);
        window.update(Action::PromptPasteImage);
        assert_eq!(
            window.attachments,
            [PathBuf::from("/a.jxl"), PathBuf::from("/b.pdf")]
        );
    }

    #[test]
    fn nothing_to_paste_is_said_and_attaches_nothing() {
        let (mut window, mut rx) = prompt();
        window.update(Action::PromptPasteImage);
        assert!(window.attachments.is_empty());
        assert!(
            std::iter::from_fn(|| rx.try_recv().ok()).any(|action| matches!(
                action,
                Action::StatusMessage(ref m) if m == "No clipboard in tests."
            ))
        );
    }
}

#[test]
fn typing_is_told_for_new_messages_but_not_edits() {
    let mut window = create_test_prompt_window();
    let (tx, mut rx) = unbounded_channel();
    window.register_action_handler(tx).unwrap();
    let key = |c| Action::Key(KeyCode::Char(c), Modifiers::from(KeyModifiers::empty()));
    window.update(key('h'));
    let sent: Vec<Action> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    assert!(sent.contains(&Action::Typing), "{sent:?}");

    window.update(Action::EditMessage(2, "text".to_string()));
    let _: Vec<Action> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    window.update(key('s'));
    let sent: Vec<Action> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    assert!(!sent.contains(&Action::Typing), "{sent:?}");
}

fn prompt_title(window: &mut PromptWindow) -> String {
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(80, 4)).unwrap();
    terminal
        .draw(|frame| window.draw(frame, frame.area()).unwrap())
        .unwrap();
    terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|cell| cell.symbol())
        .collect()
}

#[test]
fn the_next_message_can_go_without_sound() {
    let mut window = create_test_prompt_window();
    let (tx, _rx) = unbounded_channel();
    window.register_action_handler(tx).unwrap();
    window.update(Action::PromptToggleSilent);
    assert!(window.app_context.store().sends_silently());
    assert!(prompt_title(&mut window).contains("without sound"));
    // Not said while editing, which isn't sent anew
    window.update(Action::EditMessage(2, "text".to_string()));
    assert!(!prompt_title(&mut window).contains("without sound"));
    // Pressed again, it has sound
    window.update(Action::PromptToggleSilent);
    assert!(!window.app_context.store().sends_silently());
}

#[test]
fn editing_puts_the_cursor_after_the_text() {
    let mut window = create_test_prompt_window();
    let (tx, _rx) = unbounded_channel();
    window.register_action_handler(tx).unwrap();
    window.update(Action::EditMessage(10, "first\nsecond".to_string()));
    window.update(Action::Key(
        KeyCode::Char('!'),
        Modifiers::from(KeyModifiers::NONE),
    ));
    assert_eq!(window.input.text_to_string(), "first\nsecond!");
}

mod editor {
    use super::*;

    fn prompt() -> (PromptWindow, tokio::sync::mpsc::UnboundedReceiver<Action>) {
        let mut window = create_test_prompt_window();
        let (tx, rx) = unbounded_channel();
        window.register_action_handler(tx).unwrap();
        (window, rx)
    }

    fn sent(rx: &mut tokio::sync::mpsc::UnboundedReceiver<Action>) -> Vec<Action> {
        std::iter::from_fn(|| rx.try_recv().ok()).collect()
    }

    #[test]
    fn the_text_is_written_in_the_editor_and_comes_back() {
        let (mut window, mut rx) = prompt();
        window.update(Action::Paste("draft\nline".into()));
        window.update(Action::PromptOpenEditor);
        assert_eq!(sent(&mut rx), [Action::OpenEditor("draft\nline".into())]);
        window.update(Action::EditorClosed(Ok("written\nin vim".into())));
        assert_eq!(typed(&window), "written\nin vim");
        // Enter sends it as usual
        assert!(sent(&mut rx).is_empty());
    }

    #[test]
    fn an_edit_stays_an_edit() {
        let (mut window, mut rx) = prompt();
        window.update(Action::EditMessage(10, "typo".into()));
        window.update(Action::PromptOpenEditor);
        assert_eq!(sent(&mut rx), [Action::OpenEditor("typo".into())]);
        window.update(Action::EditorClosed(Ok("fixed".into())));
        assert!(matches!(window.current_mode(), Mode::Edit(10)));
        assert_eq!(typed(&window), "fixed");
    }

    #[test]
    fn a_reply_stays_a_reply() {
        let (mut window, mut rx) = prompt();
        window.update(Action::ReplyMessage(42, "q".into()));
        window.update(Action::PromptOpenEditor);
        sent(&mut rx);
        window.update(Action::EditorClosed(Ok("answer".into())));
        assert!(matches!(window.current_mode(), Mode::Reply(42)));
        assert_eq!(typed(&window), "answer");
    }

    #[test]
    fn a_failed_editor_leaves_the_text() {
        let (mut window, mut rx) = prompt();
        window.update(Action::Paste("keep me".into()));
        window.update(Action::EditorClosed(Err("vi exited with 1".into())));
        assert_eq!(typed(&window), "keep me");
        assert_eq!(
            sent(&mut rx),
            [Action::StatusMessage("vi exited with 1".into())]
        );
    }

    #[test]
    fn searches_arent_written_in_the_editor() {
        let (mut window, mut rx) = prompt();
        window.update(Action::ChatWindowSearch);
        window.update(Action::PromptOpenEditor);
        assert!(
            !sent(&mut rx)
                .iter()
                .any(|a| matches!(a, Action::OpenEditor(_)))
        );
    }
}
