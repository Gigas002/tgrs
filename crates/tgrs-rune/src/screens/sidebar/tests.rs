use tgrs_app::bridge::BackendEvent;
use tgrs_core::model::{
    Media, MediaKind, MessageContentType, MessageEntry, TdMessageSender, TextSpan,
};

use crate::app::test_support::DemoApp;

/// A picture of one pixel.
const PIXEL: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
/// The row of the first chat.
const ROW: &str = "101";

/// The app with this theme.
fn themed(file: &str) -> DemoApp {
    let mut app = DemoApp::new();
    app.theme_is(file);
    app
}

/// The numbers are those of Telegram Desktop's `.style` files.
#[test]
fn a_theme_measures_the_chat_list() {
    let app = themed(
        "base = 'tdesktop'\n[panels.folders]\nvisible = true\n[panels.chats]\nleft = []\n\
         [chat_list]\narchive = 'folder'",
    );
    // windowFiltersWidth
    let left = 72.0;
    // dialogsFilterPadding, 35 high in the middle of 54
    let search = app.rect_of("input-chat-filter");
    assert_eq!(search, [left + 7.0, 9.5, 300.0 - 18.0, 35.0]);
    // defaultDialogRow: its height, and nameLeft
    assert_eq!(app.rect_of(ROW), [left, 54.0, 300.0, 62.0]);
    assert_eq!(app.rect("You: Shared")[0], left + 68.0);
    // dialogsChatIcon and dialogsChatTypeSkip before the name
    assert_eq!(app.rect("Linebender & GPUI")[0], left + 68.0 + 17.0 + 3.0);
    // topBarHeight, and nothing between it and the list
    let header = app.rect_of("header");
    assert_eq!((header[0], header[3]), (left + 300.0, 54.0));
}

/// The numbers are those of `windowFiltersButton` and `windowFiltersMainMenu`.
#[test]
fn a_theme_measures_the_folders() {
    let app =
        themed("base = 'tdesktop'\n[panels.folders]\nvisible = true\n[panels.chats]\nleft = []");
    assert_eq!(app.rect_of("All"), [0.0, 54.0, 72.0, 62.0]);
    assert_eq!(app.rect_of("Unread"), [0.0, 116.0, 72.0, 62.0]);
    // badgePosition from the middle, and badgeHeight
    let [x, y, _, height] = app.rect_of("folder-count");
    assert_eq!([x, y, height], [36.0 + 3.0, 54.0 + 7.0, 17.0]);
    // No line but the color of the rail is between it and the chats
    let elements = app.runtime.elements().into_iter();
    let lines = elements.filter_map(|e| e.key.filter(|key| key.starts_with("edge ")));
    let lines: Vec<String> = lines.collect();
    assert!(!lines.contains(&"edge 72".to_owned()), "{lines:?}");
    assert!(lines.contains(&"edge 372".to_owned()), "{lines:?}");
}

#[test]
fn a_panel_without_a_splitter_is_sized_at_its_edge() {
    let mut app = themed("[sizes]\n'splitter.width' = 0");
    let [x, _, width, _] = app.rect_of(ROW);
    let edge = x + width;
    app.drag((edge - 1.0, 400.0), (edge + 59.0, 400.0));
    assert_eq!(app.rect_of(ROW)[2], width + 60.0);
}

/// Regression: the archive was a folder in every theme.
#[test]
fn a_theme_puts_the_archive_over_the_chats() {
    let mut app = themed("base = 'tdesktop'");
    // dialogsMenuToggle, 40 wide between two dialogsFilterPadding, and then the search box
    assert_eq!(app.rect_of("chats left 0"), [7.0, 7.0, 40.0, 40.0]);
    assert_eq!(app.rect_of("input-chat-filter")[0], 54.0);
    assert_eq!(app.rect_of("archive"), [0.0, 54.0, 300.0, 62.0]);
    assert_eq!(app.rect_of(ROW)[1], 54.0 + 62.0);
    app.click("Archived chats");
    app.shows(&["Archived chats", "Archived release notes."]);
    app.hides("You: Shared");
    app.click_at((25.0, 27.0));
    app.shows(&["You: Shared"]);
}

/// Regression: the line beside the chat list was in it, and the rows were over it.
#[test]
fn a_panel_without_a_splitter_has_its_line_over_the_chat() {
    let app = themed("base = 'tdesktop'");
    let [x, y, width, height] = app.rect_of("edge 300");
    assert_eq!((x, y, width), (300.0, 0.0, 1.0));
    assert!(height > 700.0);
    assert_eq!(app.rect_of("header")[0], 300.0);
}

/// The numbers are those of `dialogsMiniPreview`, its skips and `dialogsMiniIcon`.
#[test]
fn a_theme_shows_the_media_of_a_last_message() {
    let mut app = themed("base = 'tdesktop'");
    app.has_pictures();
    let mut last = |media: Media| {
        let mut message = MessageEntry::with_media(9, TdMessageSender::User(1), media.clone(), 0);
        let words = [media.summary(), "the sea".to_owned()];
        let words = words.map(|line| vec![TextSpan::plain(line)]).to_vec();
        message.set_parsed_content(words, MessageContentType::Media(media), None);
        let store = &app.runtime.state.session.store;
        store.chats().get_mut(&102).unwrap().last_message = Some(message);
        app.backend_says(BackendEvent::StoreUpdated {
            sidebar: true,
            timeline: false,
        });
        let said = |what: &str| {
            let says = |text: &Option<String>| text.as_ref().is_some_and(|t| t.ends_with(what));
            let mut elements = app.runtime.elements().into_iter();
            elements.find(|element| says(&element.text)).unwrap()
        };
        let (words, author) = (said("the sea"), said("You:"));
        let between = words.rect[0] - author.rect[0] - author.rect[2];
        (between, words.text.unwrap())
    };
    let photo = Media {
        minithumbnail: Some(PIXEL.to_owned()),
        ..Media::default()
    };
    assert_eq!(last(photo), (5.0 + 16.0 + 5.0, "the sea".to_owned()));
    let file = Media {
        kind: MediaKind::Document,
        file_name: "sea.pdf".to_owned(),
        ..Media::default()
    };
    let told = "sea.pdf, the sea".to_owned();
    assert_eq!(last(file), (3.0 + 18.0 + 3.0, told));
}

#[test]
fn chats_panel_renders_horizontally_when_placed_at_top() {
    let mut app = themed("[panels.chats]\nside = 'top'\nsize = 76");
    let bar = app.rect_of("chats Top");
    assert_eq!((bar[1], bar[3]), (0.0, 76.0));
    let first = app.rect_of("chat-h-101");
    let second = app.rect_of("chat-h-102");
    assert!(
        second[0] > first[0],
        "chats should lay out left-to-right: {first:?} vs {second:?}"
    );
    app.click_at((second[0] + second[2] / 2.0, second[1] + second[3] / 2.0));
    assert_eq!(app.runtime.state.session.open_chat_id(), 102);
}
