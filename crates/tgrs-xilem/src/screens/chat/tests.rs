use tgrs_app::{
    bridge::BackendCommand,
    session::{Action, MessageOp, Open, timeline::TimelineRow, view_model::chat::RowVm},
};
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

/// The day of the first message, as it is shown.
fn first_day(window: &Window) -> String {
    let Some(RowVm::Day(day)) = window.state.session.row_vm(0, false) else {
        panic!("a day is before the messages of it");
    };
    assert!(window.place(&day).is_some(), "{day}");
    day
}

#[test]
fn a_theme_says_how_days_are_written() {
    let mut window = themed(THEME);
    let long = first_day(&window);
    window.theme_is("");
    assert_ne!(first_day(&window), long);
}

#[test]
fn a_line_is_over_what_is_new() {
    let mut window = themed(THEME);
    let new = TimelineRow::UnreadDivider(2);
    window.state.session.timeline.rows.push(new);
    window.act(Action::SetComposerText(String::new()));
    let bar = window.place("2 unread messages").unwrap();
    // In the middle of the chat
    let middle = (LEFT + 1280.0) / 2.0;
    assert!((bar.center().x - middle).abs() <= 1.0, "{bar:?}");
}

/// Regression: the space under the notice took the clicks on what is there.
#[test]
fn a_notice_takes_no_clicks_beside_it() {
    let mut window = themed("");
    window.act(Action::Open(Open::PinnedMessages));
    let notice = window.place("Theme applied").unwrap();
    window.clicks_at((notice.center().x, 795.0).into());
    assert!(window.place("Pinned messages").is_none());
}

#[test]
fn what_is_unread_is_told_in_the_corner() {
    let mut window = themed("");
    window.has_no_backend();
    window.state.at_bottom = false;
    if let Some(chat) = window.state.session.store.chats().get_mut(&101) {
        chat.unread_reaction_count = 3;
    }
    window.act(Action::SetComposerText(String::new()));
    let corner = Rect::new(1200.0, 600.0, 1280.0, 750.0);
    let buttons = window.buttons().into_iter();
    let buttons: Vec<Rect> = buttons.filter(|it| corner.contains(it.center())).collect();
    let [down, reactions] = buttons[..] else {
        panic!("{buttons:?}");
    };
    assert_eq!((down.x1, down.width(), down.height()), (1264.0, 38.0, 38.0));
    assert_eq!((reactions.x0, reactions.y1), (down.x0, down.y1 - 48.0));
    let mut texts = window.texts().into_iter();
    let count = texts.find(|(says, place)| says == "3" && corner.contains(place.center()));
    let (_, count) = count.unwrap();
    assert!(count.x0 > reactions.center().x && count.y0 < reactions.y0);
    window.asked();
    window.clicks("♥");
    let asked = window.asked();
    let next = |asked: &_| matches!(asked, BackendCommand::JumpNextUnreadReaction(101));
    assert!(asked.iter().any(next), "{asked:?}");
    // Beside them, a press is on what they are over
    window.clicks_at((down.x0 - 3.0, down.center().y).into());
    assert!(window.asked().is_empty());
}

/// Masonry's list lays out a message that it hides itself, until it hears that it is gone.
#[test]
fn a_message_that_leaves_the_list_does_not_stop_the_app() {
    let mut window = Window::with_chats();
    window.clicks("Alice");
    for size in [90, 96] {
        window.takes(&format!("[fonts.message]\nsize = {size}"));
    }
    window.theme_is("");
    assert!(window.place("render cleanly").is_some());
}
