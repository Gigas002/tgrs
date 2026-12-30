use tgrs_app::session::{Action, MessageOp, Open};
use xilem::masonry::kurbo::Rect;

use crate::test_support::Window;

/// The first message she wrote.
const HERS: i64 = 1;
const THEME: &str = "base = \"tdesktop\"";
/// Where the chat begins with it.
const LEFT: f64 = 300.0;

/// Alice's chat with this theme.
fn themed(theme: &str) -> Window {
    let mut window = Window::with_chats();
    window.theme_is(theme);
    window.clicks("Alice");
    window
}

/// The middles of the buttons from `top` to `bottom` in the chat.
fn buttons(window: &Window, top: f64, bottom: f64) -> Vec<f64> {
    let area = Rect::new(LEFT, top, 1280.0, bottom);
    let buttons = window.buttons().into_iter();
    let buttons = buttons.map(|button| button.center());
    buttons
        .filter(|&middle| area.contains(middle))
        .map(|middle| middle.x)
        .collect()
}

/// The numbers are those of Telegram Desktop's `info.style` and `chat.style`.
#[test]
fn a_theme_measures_the_header_and_the_composer() {
    let window = themed(THEME);
    assert_eq!(window.place("online").unwrap().x0, LEFT + 17.0);
    // topBarSearch and topBarInfo, 40 wide, and topBarMenuToggle over the end of them
    assert_eq!(buttons(&window, 0.0, 54.0), [1181.0, 1221.0, 1256.0]);
    // historyAttach, historyAttachEmoji and historySend are 44 wide, historySendRight beside them
    let composer = buttons(&window, 754.0, 800.0);
    assert_eq!(composer, [LEFT + 24.0, 1212.0, 1256.0]);
    assert_eq!(window.place("Write a message").unwrap().x0, LEFT + 46.0);
}

/// The numbers are those of `historyReplyHeight`, `historyReplySkip` and `historyReplyCancel`.
#[test]
fn a_theme_measures_the_line_of_a_reply() {
    let mut window = themed(THEME);
    window.act(Action::Message(MessageOp::Reply, HERS));
    let title = window.place("Reply to Alice").unwrap();
    assert_eq!((title.x0, title.y0), (LEFT + 53.0, 705.0 + 7.0));
    assert_eq!(buttons(&window, 705.0, 754.0), [1280.0 - 24.5]);
    window.clicks_at((1280.0 - 24.5, 730.0).into());
    assert!(window.place("Reply to Alice").is_none());
}

/// The buttons stay beside the last line of a text.
#[test]
fn the_composer_grows_with_its_text() {
    let mut window = themed(THEME);
    let was = buttons(&window, 754.0, 800.0);
    window.act(Action::SetComposerText("one\ntwo\nthree\nfour".to_owned()));
    assert_eq!(buttons(&window, 754.0, 800.0), was);
    assert!(window.place("one\ntwo").unwrap().y0 < 740.0);
}

#[test]
fn one_pinned_message_can_be_hidden() {
    let mut window = themed(THEME);
    window.act(Action::Open(Open::PinnedMessages));
    window.act(Action::CloseOverlay);
    let title = window.place("Pinned message").unwrap();
    assert_eq!((title.x0, title.y0), (LEFT + 20.0, 54.0 + 7.0));
    // historyPinnedShowAll is where its cross is
    window.clicks_at((1280.0 - 24.5, 78.0).into());
    assert!(window.place("Pinned message").is_none());
}
