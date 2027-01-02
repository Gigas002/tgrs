use tgrs_app::{bridge::BackendEvent, session::Action, theme::panels::Panel};
use tgrs_client::model::{
    ChatFolderFilter, Media, MediaKind, MessageContentType, MessageEntry, TdMessageSender, TextSpan,
};
use xilem::masonry::{
    core::keyboard::{Key, NamedKey},
    kurbo::{Point, Rect},
};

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
            f64::from(window.state.session.panel_width(panels, Panel::Chats))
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

/// Where the row of the chat called `name` is from side to side, under what it says.
fn under(window: &Window, name: &str) -> Rect {
    let place = window.place(name).unwrap();
    let wide = window.state.settings.theme.panels.get(Panel::Chats).size;
    let left = place.x0 - 60.0;
    Rect::new(
        left,
        place.y0 - 7.0,
        left + f64::from(wide) - 20.0,
        place.y0 - 5.0,
    )
}

#[test]
fn a_press_makes_a_wave_in_a_chat() {
    let mut window = Window::with_chats();
    window.theme_is("[motion]\npress = \"ripple\"\n[colors]\n\"ripple.chat\" = \"#ffffff\"");
    let row = under(&window, "UI Design Notes");
    let middle = Point::new(row.center().x, row.center().y + 10.0);
    window.points_at(middle);
    let before = window.row(row);
    // How much of it is white, and how white the middle is
    let wave = |window: &mut Window| {
        let now = window.row(row);
        let whiter = now.iter().zip(&before).filter(|(now, was)| now > was);
        (whiter.count(), now[now.len() / 2])
    };
    window.holds(middle);
    assert_eq!(wave(&mut window).0, 0);
    window.waits(60);
    let (begun, white) = wave(&mut window);
    assert!(begun > 0 && begun < before.len(), "{begun}");
    assert_eq!(white, 255);
    window.waits(60);
    assert!(wave(&mut window).0 > begun, "it grows");
    window.waits(700);
    assert_eq!(wave(&mut window), (before.len(), 255), "all over the row");
    window.lets_go();
    window.waits(100);
    let (all, fading) = wave(&mut window);
    assert_eq!(all, before.len());
    assert!(fading < 255, "it fades");
    window.waits(200);
    let after = window.picture();
    window.waits(1000);
    assert!(window.picture() == after, "nothing of it is left");
}

#[test]
fn a_press_makes_none_unless_the_theme_wants_it() {
    let mut window = Window::with_chats();
    window.theme_is("[colors]\n\"ripple.chat\" = \"#ffffff\"");
    let row = under(&window, "UI Design Notes");
    window.holds(Point::new(row.center().x, row.center().y + 10.0));
    window.waits(300);
    assert!(!window.row(row).contains(&255));
}

#[test]
fn the_keys_press_the_button_with_the_focus() {
    for key in [Key::Character(" ".into()), Key::Named(NamedKey::Enter)] {
        let mut window = Window::with_chats();
        window.clicks("Unread");
        window.act(Action::SetFolder(ChatFolderFilter::All));
        window.presses(key.clone());
        let folder = |window: &Window| window.state.session.sidebar.folder;
        assert_eq!(folder(&window), ChatFolderFilter::All, "not yet");
        window.releases(key);
        assert_eq!(folder(&window), ChatFolderFilter::Unread);
    }
}

#[test]
fn a_press_that_leaves_the_button_does_nothing() {
    let mut window = Window::with_chats();
    let unread = window.place("Unread").unwrap().center();
    window.drags(unread, unread + (300.0, 300.0));
    assert_eq!(window.state.session.sidebar.folder, ChatFolderFilter::All);
}
