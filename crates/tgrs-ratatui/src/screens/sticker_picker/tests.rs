use super::*;
use crate::{
    app::test_support::DemoApp, ui::component_name::ComponentName,
    ui::tests::create_test_app_context,
};
use tgrs_app::bridge::BackendCommand;

/// The picker over Alice's chat, on its stickers.
fn opened() -> DemoApp {
    let mut app = DemoApp::in_chat("Alice");
    app.press("space s");
    assert_eq!(app.focused(), Some(ComponentName::StickerPicker));
    app
}

#[test]
fn it_shows_the_emoji_the_stickers_and_the_gifs_by_tab() {
    let mut app = opened();
    app.shows(&["[Stickers]", "Emoji", "GIFs", "🦀", "1/8"]);
    app.press("space");
    app.shows(&["[GIFs]", "@gif trending"]);
    app.press("space");
    app.shows(&["[Emoji]", "😂"]);
}

#[test]
fn sending_a_sticker_closes_the_picker() {
    let mut app = opened();
    app.press("right enter");
    let sent = app.sent();
    assert!(
        sent.iter()
            .any(|c| matches!(c, BackendCommand::SendSticker { .. })),
        "{sent:?}"
    );
    assert_ne!(app.focused(), Some(ComponentName::StickerPicker));
}

#[test]
fn an_emoji_goes_to_the_prompt_and_the_picker_stays() {
    let mut app = opened();
    app.press("space space enter enter");
    assert_eq!(app.focused(), Some(ComponentName::StickerPicker));
    let text = app.context.session().composer.text.clone();
    assert_eq!(text.chars().count(), 2, "{text}");
}

#[test]
fn a_gif_topic_starts_its_search_in_the_prompt() {
    let mut app = opened();
    app.press("space down enter");
    assert_eq!(app.focused(), Some(ComponentName::Prompt));
    assert!(app.context.session().composer.text.starts_with("@gif "));
}

#[test]
fn arrows_move_through_the_grid() {
    let mut picker = StickerPicker::new(create_test_app_context());
    picker.items = (0..7).map(|_| Item::Emoji("🙂")).collect();
    picker.columns = 3;
    let at = |picker: &StickerPicker| picker.selected;

    picker.update(Action::StickerPickerUp);
    picker.update(Action::StickerPickerLeft);
    assert_eq!(at(&picker), 0);
    picker.update(Action::StickerPickerRight);
    picker.update(Action::StickerPickerDown);
    assert_eq!(at(&picker), 4);
    // The last row has only the 7th
    picker.update(Action::StickerPickerDown);
    assert_eq!(at(&picker), 6);
    picker.update(Action::StickerPickerDown);
    picker.update(Action::StickerPickerRight);
    assert_eq!(at(&picker), 6);
    picker.update(Action::StickerPickerUp);
    assert_eq!(at(&picker), 3);
}

#[cfg(feature = "media-preview")]
#[test]
fn sticker_images_are_requested_and_drawn_in_the_picker() {
    use crate::app::action::{PreviewDecodedPayload, PreviewRequest};
    use ratatui::{Terminal, backend::TestBackend, style::Color};
    use tgrs_app::bridge::BackendEvent;
    use tgrs_core::model::{MediaFile, StickerEntry, StickerSetEntry};

    let preview = MediaFile {
        id: 55,
        ..MediaFile::default()
    };
    let entry = StickerEntry {
        preview: Some(preview),
        preview_fallback: Some(MediaFile {
            id: 56,
            ..MediaFile::default()
        }),
        emoji: "🐱".to_owned(),
        ..StickerEntry::default()
    };
    let context = create_test_app_context();
    context.store().set_open_chat_id_i64(1);
    let mut picker = StickerPicker::new(Arc::clone(&context));
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    picker.register_action_handler(tx).unwrap();
    context.act(SessionAction::TogglePicker);
    context.act(SessionAction::SetPickerTab(PickerTab::Stickers));
    context.act(SessionAction::Backend(BackendEvent::StickerSetsLoaded(
        vec![StickerSetEntry::recent(vec![entry])],
    )));
    picker.update(Action::SessionChanged);
    let mut sent = || -> Vec<Action> { std::iter::from_fn(|| rx.try_recv().ok()).collect() };

    let mut terminal = Terminal::new(TestBackend::new(100, 30)).unwrap();
    terminal
        .draw(|frame| picker.draw(frame, frame.area()).unwrap())
        .unwrap();
    assert_eq!(
        sent(),
        [Action::LoadPreview(PreviewRequest {
            message_id: 0,
            file_id: 55,
            path: None,
        })]
    );

    picker.update(Action::PreviewDecoded(PreviewDecodedPayload {
        request: PreviewRequest {
            message_id: 0,
            file_id: 55,
            path: None,
        },
        result: Err("thumbnail unavailable".to_owned()),
    }));
    terminal
        .draw(|frame| picker.draw(frame, frame.area()).unwrap())
        .unwrap();
    assert_eq!(
        sent(),
        [Action::LoadPreview(PreviewRequest {
            message_id: 0,
            file_id: 56,
            path: None,
        })]
    );

    picker.update(Action::PreviewDecoded(PreviewDecodedPayload {
        request: PreviewRequest {
            message_id: 0,
            file_id: 56,
            path: None,
        },
        result: Ok(image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
            32,
            32,
            image::Rgb([10, 200, 10]),
        ))),
    }));
    terminal
        .draw(|frame| picker.draw(frame, frame.area()).unwrap())
        .unwrap();
    assert!(
        terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .any(|cell| cell.fg == Color::Rgb(10, 200, 10) || cell.bg == Color::Rgb(10, 200, 10)),
        "the decoded sticker image is drawn"
    );
}
