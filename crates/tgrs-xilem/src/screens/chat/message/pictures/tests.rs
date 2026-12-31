use tgrs_app::bridge::{BackendCommand, BackendEvent};
use tgrs_client::model::{
    Media, MediaFile, MessageContentType, MessageEntry, TdMessageSender, TextSpan,
};
use xilem::masonry::kurbo::Rect;

use super::*;
use crate::test_support::Window;

/// A picture of 1000×600 pixels that `sender` sent with this `caption`, if it isn't empty.
fn picture(kind: MediaKind, sender: i64, caption: &str) -> MessageEntry {
    let media = Media {
        kind,
        file: MediaFile {
            id: 90,
            local_path: String::new(),
            is_downloaded: false,
            size: 2048,
        },
        file_name: String::new(),
        mime_type: String::new(),
        duration_secs: 72,
        width: 1000,
        height: 600,
        preview: None,
        thumbnail: None,
        minithumbnail: Some("aGk=".to_owned()),
        ..Media::default()
    };
    let mut content = vec![vec![TextSpan::plain(media.summary())]];
    if !caption.is_empty() {
        content.push(vec![TextSpan::plain(caption)]);
    }
    let is = MessageContentType::Media(media);
    let sender = TdMessageSender::User(sender);
    let (no_link, no_reply, none) = (None, None, Vec::new());
    MessageEntry::from_parts(
        90,
        sender,
        content,
        is,
        no_link,
        no_reply,
        1_797_314_300,
        false,
        false,
        none,
        true,
    )
}

/// The window with this theme, and `message` at the end of Alice's chat.
fn showing(theme: &str, message: MessageEntry) -> Window {
    let mut window = Window::with_chats();
    window.theme_is(theme);
    window.clicks("Alice");
    window.has_no_backend();
    let store = &window.state.session.store;
    store.open_chat_messages().insert_messages(vec![message]);
    window.act(Action::Backend(BackendEvent::StoreUpdated {
        sidebar: false,
        timeline: true,
    }));
    window.asked();
    window
}

const ALICE: i64 = 101;
const ME: i64 = 1;
const EDGES: &str = "base = 'tdesktop'";
/// Where the chat begins with it.
const LEFT: f64 = 300.0;
/// Where the messages end: historyPaddingBottom and msgMargin are over the composer.
const BOTTOM: f64 = 800.0 - 46.0 - 8.0 - 2.0;

/// The numbers are those of Telegram Desktop's `Photo` and `chat.style`.
#[test]
fn a_picture_alone_is_all_of_its_bubble() {
    let photo = picture(MediaKind::Photo, ALICE, "");
    let mut window = showing(EDGES, photo.clone());
    // maxMediaSize wide, beside msgMargin
    let place = window.as_wide_as(430.0).unwrap();
    let left = LEFT + 16.0;
    let whole = Rect::new(left, BOTTOM - 258.0, left + 430.0, BOTTOM);
    assert_eq!(place, whole);
    assert!(window.place("Photo").is_none_or(|at| at.x0 < LEFT));
    window.clicks_at(place.center());
    let asked = window.asked();
    let opens = |command: &BackendCommand| matches!(command, BackendCommand::OpenMedia { .. });
    assert!(asked.iter().any(opens), "{asked:?}");

    // It was a picture with space around it, and what it is
    let window = showing("", photo);
    let mut texts = window.texts().into_iter();
    assert!(texts.any(|(says, at)| says.contains("📷 Photo") && at.x0 > 320.0));
}

#[test]
fn a_caption_stands_under_its_picture_in_a_bubble_as_wide() {
    let window = showing(EDGES, picture(MediaKind::Photo, ME, "A caption"));
    let bubble = window.as_wide_as(430.0).unwrap();
    assert_eq!((bubble.x1, bubble.y1), (1280.0 - 16.0, BOTTOM));
    let mut texts = window.texts().into_iter();
    let (says, text) = texts.rfind(|(says, _)| says.ends_with("caption")).unwrap();
    // msgPadding at the side, mediaCaptionSkip over the text
    let corner = (bubble.x0 + 11.0, bubble.y0 + 258.0 + 5.0);
    assert_eq!(
        (says.as_str(), text.x0, text.y0),
        ("A caption", corner.0, corner.1)
    );
    // The time is at the other side
    assert_eq!(text.x1, bubble.x1 - 11.0);
}

#[test]
fn a_video_has_its_length_on_it() {
    let window = showing(EDGES, picture(MediaKind::Video, ALICE, ""));
    let video = window.as_wide_as(430.0).unwrap();
    // msgDateImgDelta and msgDateImgPadding
    let length = window.place("1:12, 2.0 KiB").unwrap();
    assert_eq!(
        (length.x0, length.y0),
        (video.x0 + 4.0 + 8.0, video.y0 + 4.0 + 2.0)
    );
}

#[test]
fn only_the_outer_corners_of_an_album_are_round() {
    let of = |row, at| tile_corners([1.0, 2.0, 3.0, 4.0], row, at);
    // One over two
    assert_eq!(of((0, 2), (0, 1)), [1.0, 2.0, 0.0, 0.0]);
    assert_eq!(of((1, 2), (0, 2)), [0.0, 0.0, 0.0, 4.0]);
    assert_eq!(of((1, 2), (1, 2)), [0.0, 0.0, 3.0, 0.0]);
    assert_eq!(of((0, 1), (0, 1)), [1.0, 2.0, 3.0, 4.0]);
}
