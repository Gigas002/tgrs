use super::*;
use crate::{
    app::{
        action::{Action, Modifiers},
        test_support::DemoApp,
    },
    ui::{
        component_name::ComponentName,
        tests::{create_mock_message, create_test_app_context},
    },
};
use crossterm::event::{KeyCode, KeyModifiers};
use tgrs_app::bridge::{BackendCommand, BackendEvent};

fn create_test_chat_window() -> ChatWindow {
    let app_context = create_test_app_context();
    ChatWindow::new(app_context)
}

fn setup_messages(window: &mut ChatWindow, messages: Vec<MessageEntry>) {
    let tg_context = window.app_context.store();
    tg_context.set_open_chat_id_i64(1);
    {
        let mut store = tg_context.open_chat_messages();
        store.clear();
        store.insert_messages(messages);
    }
    window
        .app_context
        .act(SessionAction::Backend(BackendEvent::StoreUpdated {
            sidebar: true,
            timeline: true,
        }));
    window.sync();
}

#[cfg(feature = "media-preview")]
fn with_action_rx(window: &mut ChatWindow) -> tokio::sync::mpsc::UnboundedReceiver<Action> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    window.register_action_handler(tx).unwrap();
    rx
}

#[cfg(feature = "media-preview")]
fn sent(rx: &mut tokio::sync::mpsc::UnboundedReceiver<Action>) -> Vec<Action> {
    std::iter::from_fn(|| rx.try_recv().ok()).collect()
}

#[test]
fn test_chat_window_selection_by_id() {
    let mut window = create_test_chat_window();
    let messages = vec![
        create_mock_message(100, "First"),
        create_mock_message(200, "Second"),
        create_mock_message(300, "Third"),
    ];
    setup_messages(&mut window, messages);
    window.message_list_state.select(Some(1));
    let selected_id = window
        .message_list_state
        .selected()
        .and_then(|idx| window.message_list.get(idx).map(|m| m.id()));
    assert_eq!(selected_id, Some(200));
}

#[test]
fn test_chat_window_navigation() {
    let mut window = create_test_chat_window();
    let messages = vec![
        create_mock_message(1, "One"),
        create_mock_message(2, "Two"),
        create_mock_message(3, "Three"),
    ];
    setup_messages(&mut window, messages);
    window.focus(); // Key events only handled when focused
    let modifiers = Modifiers::from(KeyModifiers::empty());
    window.update(Action::Key(KeyCode::Down, modifiers.clone()));
    window.update(Action::Key(KeyCode::Up, modifiers.clone()));
    // From the newest: it can't go further down
    let selected = window.message_list_state.selected();
    assert_eq!(selected, Some(1));
}

#[cfg(feature = "media-preview")]
mod previews {
    use super::*;
    use crate::{
        app::action::{PreviewDecodedPayload, PreviewRequest},
        ui::tests::create_mock_photo_message,
    };
    use ratatui::{Terminal, backend::TestBackend, buffer::Buffer, style::Color};

    const RED: Color = Color::Rgb(200, 10, 10);

    fn render(window: &mut ChatWindow) -> Buffer {
        let mut terminal = Terminal::new(TestBackend::new(60, 30)).unwrap();
        terminal
            .draw(|frame| window.draw(frame, frame.area()).unwrap())
            .unwrap();
        terminal.backend().buffer().clone()
    }

    fn draw(window: &mut ChatWindow) -> String {
        let buffer = render(window);
        buffer
            .content()
            .chunks(usize::from(buffer.area.width))
            .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn photos_are_previewed_in_the_chat() {
        let mut window = create_test_chat_window();
        let mut rx = with_action_rx(&mut window);
        setup_messages(
            &mut window,
            vec![
                create_mock_message(1, "before"),
                create_mock_photo_message(2, 30),
            ],
        );

        let screen = draw(&mut window);
        assert!(screen.contains("[loading preview…]"), "{screen}");
        let request = PreviewRequest {
            message_id: 2,
            file_id: 30,
            path: None,
        };
        assert_eq!(sent(&mut rx), vec![Action::LoadPreview(request.clone())]);

        window.update(Action::PreviewDecoded(PreviewDecodedPayload {
            request,
            result: Ok(image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
                64,
                48,
                image::Rgb([200, 10, 10]),
            ))),
        }));
        let screen = draw(&mut window);
        assert!(!screen.contains("loading preview"), "{screen}");
        let buffer = render(&mut window);
        assert!(
            buffer
                .content()
                .iter()
                .any(|cell| cell.fg == RED || cell.bg == RED),
            "the image is drawn"
        );
        assert!(
            sent(&mut rx).is_empty(),
            "loaded previews aren't requested again"
        );
    }

    /// An item that doesn't fit at the top of the pane (the list leaves its rows blank)
    /// gets no image: it is neither asked for nor drawn over the rows above.
    #[test]
    fn a_preview_cut_by_the_top_of_the_pane_is_skipped() {
        let mut window = create_test_chat_window();
        let mut rx = with_action_rx(&mut window);
        // The photo, then seven messages of three rows each (name, text, gap): 21 of the
        // pane's 27 rows, leaving the photo 6 of the 11 it needs
        let mut messages = vec![create_mock_photo_message(1, 30)];
        messages.extend((2..=8).map(|id| {
            MessageEntry::plain(
                id,
                tgrs_core::model::TdMessageSender::User(2 + id % 2),
                "text",
                0,
            )
        }));
        setup_messages(&mut window, messages);
        let screen = draw(&mut window);
        assert!(!screen.contains("loading preview"), "{screen}");
        assert!(sent(&mut rx).is_empty(), "the cut photo isn't asked for");
    }

    #[test]
    fn messages_without_images_get_no_preview() {
        let mut window = create_test_chat_window();
        let mut rx = with_action_rx(&mut window);
        setup_messages(
            &mut window,
            vec![
                create_mock_message(1, "text"),
                crate::ui::tests::create_mock_media_message(2, "a.zip"),
            ],
        );
        let screen = draw(&mut window);
        assert!(!screen.contains("preview"), "{screen}");
        assert!(sent(&mut rx).is_empty());
    }
}

mod layout {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};
    use tgrs_core::model::TdMessageSender;

    fn screen(window: &mut ChatWindow, width: u16, height: u16) -> Vec<String> {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| window.draw(frame, frame.area()).unwrap())
            .unwrap();
        let buffer = terminal.backend().buffer();
        buffer
            .content()
            .chunks(usize::from(width))
            .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
            .collect()
    }

    fn message(id: i64, sender: i64, text: &str, timestamp: i32) -> MessageEntry {
        MessageEntry::plain(id, TdMessageSender::User(sender), text, timestamp)
    }

    // 2023-11-14 22:13 UTC
    const T: i32 = 1_700_000_000;

    #[test]
    fn messages_are_grouped_by_sender_with_day_separators() {
        let mut window = create_test_chat_window();
        setup_messages(
            &mut window,
            vec![
                message(1, 1, "first", T),
                message(2, 1, "second", T + 120),
                message(3, 2, "reply", T + 180),
                message(4, 2, "tomorrow", T + 86_400),
            ],
        );
        let rows = screen(&mut window, 50, 20);
        let text = rows.join("\n");
        // One header per sender group; the 2nd message has none
        assert_eq!(text.matches("first").count(), 1, "{text}");
        let first = rows.iter().position(|row| row.contains("first")).unwrap();
        let second = rows.iter().position(|row| row.contains("second")).unwrap();
        assert_eq!(
            second,
            first + 1,
            "grouped messages follow directly:\n{text}"
        );
        // Two day separators: before the first message and before "tomorrow"
        let separators = rows.iter().filter(|row| row.contains("── 20")).count();
        assert_eq!(separators, 2, "{text}");
        // Nothing is read yet: the unread divider comes before the first message
        let divider = rows.iter().position(|row| row.contains(" New ")).unwrap();
        assert!(divider < first, "{text}");
        assert_eq!(
            text.matches("Unknown").count(),
            3,
            "one header per group:\n{text}"
        );
    }

    #[test]
    fn reactions_and_the_pin_are_shown_under_the_message() {
        use tgrs_core::model::Reaction;
        let mut window = create_test_chat_window();
        let mut pinned = message(1, 1, "vote", T).with_reactions(vec![
            Reaction {
                emoji: "👍".into(),
                count: 3,
                chosen: true,
            },
            Reaction {
                emoji: "🔥".into(),
                count: 1,
                chosen: false,
            },
        ]);
        pinned.set_is_pinned(true);
        setup_messages(&mut window, vec![pinned]);
        let rows = screen(&mut window, 40, 12);
        let text = rows.join("\n");
        let vote = rows.iter().position(|row| row.contains("vote")).unwrap();
        // Wide emoji take two cells in the buffer, so compare without spaces
        let chips = rows[vote + 1].replace(' ', "");
        assert!(chips.contains("📌👍3🔥1"), "{text}");
    }

    #[test]
    fn the_selected_message_is_framed_by_a_card() {
        let mut window = create_test_chat_window();
        setup_messages(
            &mut window,
            vec![message(1, 1, "hello", T), message(2, 1, "world", T + 60)],
        );
        window.focus();
        window.message_list_state.select(Some(1));
        let rows = screen(&mut window, 40, 16);
        let text = rows.join("\n");
        assert!(
            rows[0].starts_with("┌ Chat "),
            "the pane is titled:\n{text}"
        );
        // A grouped continuation gets an empty top border and its time below
        let world = rows.iter().position(|row| row.contains("world")).unwrap();
        assert!(rows[world - 1].contains('╭'), "{text}");
        assert!(rows[world].contains("│ world"), "{text}");
        assert!(rows[world + 1].contains('╰'), "{text}");
        assert!(
            rows[world + 1].contains(':'),
            "time on the bottom border:\n{text}"
        );
        assert!(!rows[world - 2].contains('╭'), "{text}");
    }
}

#[test]
fn without_an_open_chat_a_hint_is_shown() {
    use ratatui::{Terminal, backend::TestBackend};
    let mut window = create_test_chat_window();
    let mut terminal = Terminal::new(TestBackend::new(50, 9)).unwrap();
    terminal
        .draw(|frame| window.draw(frame, frame.area()).unwrap())
        .unwrap();
    let text: String = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|cell| cell.symbol())
        .collect();
    assert!(text.contains("Select a chat to start messaging"), "{text}");
}

/// A photo whose chat preview is `size` bytes, on disk at `local_path` when given.
#[cfg(feature = "media-preview")]
fn photo_with_preview(size: i64, local_path: Option<&std::path::Path>) -> MessageEntry {
    use tgrs_core::model::TdMessageSender;
    use tgrs_core::model::{Media, MediaFile, MediaKind};
    let thumbnail = MediaFile {
        id: 3,
        size,
        is_downloaded: local_path.is_some(),
        local_path: local_path
            .map(|p| p.display().to_string())
            .unwrap_or_default(),
    };
    let media = Media {
        kind: MediaKind::Photo,
        file: MediaFile {
            id: 4,
            ..MediaFile::default()
        },
        file_name: String::new(),
        mime_type: "image/jpeg".to_owned(),
        duration_secs: 0,
        width: 0,
        height: 0,
        minithumbnail: None,
        preview: None,
        thumbnail: Some(thumbnail),
        ..Media::default()
    };
    MessageEntry::with_media(1, TdMessageSender::User(1), media, 0)
}

#[cfg(feature = "media-preview")]
#[test]
fn previews_follow_the_media_settings() {
    use crate::settings::Media;
    let auto = Media {
        auto_download_previews: true,
        max_preview_size: 1000,
        ..Media::default()
    };
    let manual = Media::default();
    let small = photo_with_preview(1000, None);
    let big = photo_with_preview(1001, None);
    assert!(ChatWindow::preview_file(auto, &small).is_some());
    assert!(ChatWindow::preview_file(auto, &big).is_none());
    assert_eq!(ChatWindow::preview_rows(auto, &big), 0);
    assert!(ChatWindow::preview_file(manual, &small).is_none());

    // Downloaded ones show whatever the settings
    let dir = std::env::temp_dir().join(format!("tgrs-preview-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("thumb.jpg");
    std::fs::write(&path, b"jpeg").unwrap();
    let downloaded = photo_with_preview(5000, Some(&path));
    assert!(ChatWindow::preview_file(manual, &downloaded).is_some());
    assert!(ChatWindow::preview_rows(auto, &downloaded) > 0);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn message_keys_run_on_the_selected_message() {
    let mut app = DemoApp::in_chat("Alice");
    // Someone else's
    app.press("e");
    app.shows(&["Only your own"]);
    app.press("g");
    assert!(app.sent().is_empty());
    app.press("P");
    assert!(matches!(
        app.sent()[..],
        [BackendCommand::PinMessage { pin: true, .. }]
    ));
    app.press("L");
    assert!(matches!(
        app.sent()[..],
        [BackendCommand::CopyMessageLink { .. }]
    ));
    app.press("d");
    assert!(matches!(
        app.sent()[..],
        [BackendCommand::DeleteMessages { revoke: true, .. }]
    ));
}

#[test]
fn marked_messages_are_forwarded_together() {
    let mut app = DemoApp::in_chat("Alice");
    app.press("v up v");
    app.shows(&["2 selected"]);
    app.press("f");
    app.type_text("design");
    app.press("enter");
    let sent = app.sent();
    assert!(
        matches!(
            sent.last(),
            Some(BackendCommand::ForwardMessages { message_ids, .. }) if message_ids.len() == 2
        ),
        "{sent:?}"
    );
    app.hides("2 selected");
}

#[test]
fn esc_unmarks_the_messages_and_stays() {
    let mut app = DemoApp::in_chat("Alice");
    app.press("v esc");
    app.shows(&["Selection cleared"]);
    assert_eq!(app.focused(), Some(ComponentName::Chat));
    app.press("y");
    assert!(matches!(app.sent()[..], [BackendCommand::CopyText(_)]));
}

#[test]
fn g_goes_to_the_message_answered() {
    let mut app = DemoApp::in_chat("Linebender");
    app.press("g y");
    assert_eq!(
        app.sent(),
        [BackendCommand::CopyText(
            "Welcome to GPUI 0.3 on Wayland!".into()
        )]
    );
}

#[cfg(feature = "sponsored-messages")]
#[test]
fn sponsored_card_supports_cta_and_disclosure_actions() {
    use tgrs_app::{bridge::BackendEvent, session::overlay::Overlay};
    use tgrs_core::model::SponsoredMessage;

    let mut app = DemoApp::in_chat("Alice");
    let chat_id = app.context.store().open_chat_id_i64();
    app.context
        .store()
        .set_open_chat_sponsored(vec![SponsoredMessage {
            message_id: 999,
            is_recommended: false,
            can_be_reported: true,
            title: "RustConf".into(),
            body: "Join the community".into(),
            sponsor_url: "https://rustconf.com".into(),
            button_text: "Register".into(),
            sponsor_info: "Rust Foundation".into(),
            additional_info: "Official sponsor".into(),
        }]);
    app.backend_says(BackendEvent::StoreUpdated {
        sidebar: false,
        timeline: true,
    });
    let _ = app.sent();

    app.press("O");
    let sent = app.sent();
    assert!(
        sent.iter().any(|c| matches!(
            c,
            BackendCommand::ClickSponsoredMessage {
                chat_id: cid,
                message_id: 999,
                ..
            } if *cid == chat_id
        )),
        "expected ClickSponsoredMessage in {sent:?}"
    );

    app.press("I");
    assert!(matches!(
        app.context.session().overlay,
        Overlay::SponsoredInfo { chat_id: cid, .. } if cid == chat_id
    ));
}
