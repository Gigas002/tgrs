use tgrs_app::{bridge::BackendEvent, session::Action};
use tgrs_client::model::{
    ChatFolderFilter, Media, MediaKind, MessageContentType, MessageEntry, TdMessageSender, TextSpan,
};
use xilem::masonry::kurbo::Point;

use crate::test_support::Window;

/// A picture of one pixel.
#[cfg(feature = "media-preview")]
const PIXEL: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

/// The left edge of what says `text`.
fn left(window: &Window, text: &str) -> f64 {
    window.place(text).unwrap().x0
}

#[test]
fn a_dragged_splitter_sizes_its_panel() {
    // Over the edge of the chats, and with a place of its own
    for look in ["[sizes]\n\"splitter.width\" = 0", ""] {
        let mut window = Window::with_chats();
        window.theme_is(look);
        window.clicks("Alice");
        let chat = left(&window, "Write a message");
        let width = |window: &Window| {
            let panels = &window.state.settings.theme.panels;
            f64::from(
                window
                    .state
                    .session
                    .panel_width(panels, super::Panel::Chats),
            )
        };
        let folders = if look.is_empty() { 72.0 } else { 68.0 };
        let edge = Point::new(folders + width(&window), 600.0);
        let edge = if look.is_empty() {
            edge + (2.0, 0.0)
        } else {
            edge - (2.0, 0.0)
        };
        let was = width(&window);
        window.drags(edge, edge + (70.0, 5.0));
        assert_eq!(width(&window), was + 70.0, "{look:?}");
        assert_eq!(left(&window, "Write a message"), chat + 70.0, "{look:?}");
    }
}

#[test]
fn the_archive_is_a_row_where_the_theme_says_so() {
    let mut window = Window::with_chats();
    assert!(window.place("Archived chats").is_none());
    window.theme_is("[chat_list]\narchive = \"row\"");
    window.clicks("Archived chats");
    assert!(window.place("Old Releases").is_some());
    assert!(window.place("UI Design Notes").is_none());
}

#[test]
fn a_photo_is_asked_for_once() {
    let mut window = Window::with_chats();
    let path = std::path::Path::new("/nonexistent/photo.jpg");
    assert!(window.state.photo(path).is_none());
    assert!(window.state.photo(path).is_none());
    assert_eq!(window.photos_asked_for(), [path]);
}

/// The numbers are those of `dialogsMiniPreview`, its skips and `dialogsMiniIcon`.
#[test]
fn a_theme_shows_the_media_of_a_last_message() {
    let mut window = Window::with_chats();
    window.theme_is("base = 'tdesktop'");
    window.has_no_backend();
    let mut last = |media: Media| {
        let mut message = MessageEntry::with_media(9, TdMessageSender::User(1), media.clone(), 0);
        let words = [media.summary(), "the sea".to_owned()];
        let words = words.map(|line| vec![TextSpan::plain(line)]).to_vec();
        message.set_parsed_content(words, MessageContentType::Media(media), None);
        let store = &window.state.session.store;
        store.chats().get_mut(&102).unwrap().last_message = Some(message);
        window.act(Action::Backend(BackendEvent::StoreUpdated {
            sidebar: true,
            timeline: false,
        }));
        let texts = window.texts().into_iter();
        let mut texts = texts.skip_while(|(text, _)| text != "You:");
        let (_, author) = texts.next().unwrap();
        let (told, words) = texts.next().unwrap();
        (words.x0 - author.x1, told)
    };
    #[cfg(feature = "media-preview")]
    {
        let photo = Media {
            minithumbnail: Some(PIXEL.to_owned()),
            ..Media::default()
        };
        assert_eq!(last(photo), (5.0 + 16.0 + 5.0, "the sea".to_owned()));
    }
    let file = Media {
        kind: MediaKind::Document,
        file_name: "sea.pdf".to_owned(),
        ..Media::default()
    };
    let told = "sea.pdf, the sea".to_owned();
    assert_eq!(last(file), (3.0 + 18.0 + 3.0, told));
}

/// Regression: the count took the presses on it.
#[test]
fn a_press_on_the_count_of_a_folder_opens_it() {
    let mut window = Window::with_chats();
    let texts = window.texts();
    let mut after = texts.iter().skip_while(|(says, _)| says != "Unread");
    let count = after.find(|(says, _)| says == "2").unwrap().1;
    assert_ne!(
        window.state.session.sidebar.folder,
        ChatFolderFilter::Unread
    );
    window.clicks_at(count.center());
    assert_eq!(
        window.state.session.sidebar.folder,
        ChatFolderFilter::Unread
    );
}
