use tgrs_app::bridge::BackendCommand;
use tgrs_client::model::{MessageEntry, TdMessageSender};
use xilem::masonry::kurbo::{Point, Rect};

use crate::test_support::Window;

const ALICE: i64 = 101;
const ME: i64 = 1;
const TDESKTOP: &str = "base = 'tdesktop'";

/// How wide the button to react is, and its closed height.
const REACT: [f64; 2] = [36.0, 32.0];

/// What message 12 quotes at the end of the demo's group.
const WELCOME: &str = "Welcome";

/// The app with a message that `sender` sent at the end of a chat.
fn showing(theme: &str, sender: i64) -> Window {
    let sender = TdMessageSender::User(sender);
    let words = MessageEntry::plain(90, sender, "Look here", 1_797_314_300);
    Window::showing(theme, words)
}

/// Where the button to react is, if it is there.
fn react(window: &Window) -> Option<Rect> {
    let as_wide = window.all_as_wide_as(REACT[0]).into_iter();
    let mut buttons = as_wide.filter(|place| place.height() >= REACT[1]);
    buttons.next()
}

/// Whether the buttons to reply and to react are there.
fn shown(window: &Window) -> [bool; 2] {
    [window.place("Reply").is_some(), react(window).is_some()]
}

/// Moves the pointer to what says `text`, which is at this place.
fn points_at(window: &mut Window, text: &str) -> Rect {
    let place = window.place(text).unwrap_or_else(|| {
        panic!("{text:?} isn't in {:#?}", window.texts());
    });
    window.points_at(place.center());
    place
}

/// The same numbers as in `a_message_under_the_pointer_has_buttons_to_reply_and_to_react` of
/// `tgrs-rune`.
#[test]
fn a_message_under_the_pointer_has_buttons_to_reply_and_to_react() {
    let mut window = Window::with_chats();
    window.clicks("Linebender & GPUI");
    window.theme_is(TDESKTOP);
    let text = points_at(&mut window, WELCOME);
    window.waits(200);
    assert_eq!(shown(&window), [true, false]);
    window.waits(100);
    window.waits(200);
    assert_eq!(shown(&window), [true, true]);

    let button = react(&window).unwrap();
    let words = window.place("Reply").unwrap();
    // Its middle is as far before the end of the other one as it is wide
    let wide = words.width() + 12.0;
    assert!((words.center().x + wide - button.x1).abs() < 1.0);
    // Both are out of the bubble
    assert!(words.y0 < text.y0 - 5.0 && button.y1 > text.y1 + 8.0);

    // They stay a moment after the pointer has left
    window.points_at(Point::new(5.0, 5.0));
    window.waits(200);
    assert_eq!(shown(&window), [true, true]);
    window.waits(100);
    window.waits(200);
    assert_eq!(shown(&window), [false, false]);

    points_at(&mut window, WELCOME);
    window.waits(200);
    window.clicks("Reply");
    let reply = window.state.session.composer.reply_to.as_ref();
    assert_eq!(reply.map(|reply| reply.0), Some(12));
}

#[test]
fn the_button_to_react_opens_to_more_reactions() {
    let mut window = showing(TDESKTOP, ALICE);
    points_at(&mut window, "Look here");
    window.waits(300);
    window.waits(200);
    let button = react(&window).unwrap();
    assert_eq!(button.height(), REACT[1]);
    window.points_at(button.center());
    window.waits(10);
    window.waits(400);
    // Over it, where the list ends under it
    let open = react(&window).unwrap();
    assert_eq!((open.y1, open.height()), (button.y1, REACT[1] + 100.0));
    let middle = |window: &Window, emoji| window.place(emoji).map(|place| place.center().y);
    let first = middle(&window, "👍").unwrap();
    let second = middle(&window, "👎").unwrap();
    assert!((first - second - 28.0).abs() < 1.0, "{first} {second}");

    // The others are found with the wheel
    window.asked();
    // Twice, for the list doesn't know at first how high what wasn't seen is
    window.scrolls(button.center(), -1000.0);
    window.waits(10);
    window.scrolls(button.center(), -1000.0);
    let last = middle(&window, "😁").unwrap();
    assert!((last - open.y0 - 18.0).abs() < 1.0, "{last} {open:?}");
    window.clicks_at(Point::new(button.center().x, last));
    let asked = window.asked();
    let reacts = |command: &BackendCommand| {
        matches!(command, BackendCommand::SetReaction { message_id: 90, .. })
    };
    assert!(asked.iter().any(reacts), "{asked:?}");
    window.waits(400);
    assert_eq!(react(&window), None);
}

#[test]
fn they_come_and_go_in_time() {
    let mut window = showing(TDESKTOP, ALICE);
    points_at(&mut window, "Look here");
    assert_eq!(window.looks_in(), Some(300));
    window.waits(300);
    window.waits(200);
    let button = react(&window).unwrap().center();
    window.points_at(button);
    window.waits(400);
    window.looks_in();
    window.points_at(Point::new(5.0, 5.0));
    assert_eq!(window.looks_in(), Some(50));
}

#[test]
fn own_messages_have_that_at_their_left() {
    let mut window = showing(TDESKTOP, ME);
    let text = points_at(&mut window, "Look here");
    window.waits(300);
    window.waits(200);
    assert_eq!(shown(&window), [false, true]);
    let button = react(&window).unwrap();
    assert_eq!(button.center().x, text.x0 - 11.0 - 7.0);
}

#[test]
fn a_theme_goes_without_them() {
    let mut window = showing("", ALICE);
    points_at(&mut window, "Look here");
    window.waits(300);
    window.waits(200);
    assert_eq!(shown(&window), [false, false]);
}

/// As in `UnwrappedMedia::reactionButtonCenterOverride`.
#[test]
fn what_has_no_bubble_has_the_button_to_react_on_it() {
    for sender in [ALICE, ME] {
        let from = TdMessageSender::User(sender);
        let emoji = MessageEntry::plain(90, from, "👍", 1_797_314_300);
        let mut window = Window::showing(TDESKTOP, emoji);
        let letter = points_at(&mut window, "👍");
        window.waits(300);
        window.waits(200);
        let button = react(&window).unwrap();
        let times = window.texts().into_iter().filter(|(says, place)| {
            says.contains(':') && place.y1 > button.y0 && place.y0 < button.y1
        });
        let times: Vec<_> = times.map(|(_, place)| place).collect();
        assert!(!times.is_empty());
        if sender == ME {
            // The time is there, in a pill
            assert!(times.iter().all(|time| button.x1 < time.x0), "{times:?}");
            assert!(times.iter().all(|time| button.x1 > time.x0 - 10.0));
        } else {
            // The emoji is in the middle of a square
            assert_eq!(button.x1, letter.center().x + letter.height() / 2.0);
        }
    }
}

/// Nothing tells a widget of Masonry that what is around it has moved it.
#[test]
fn the_buttons_go_with_their_message() {
    const HERS: &str = "Message 55";
    let says = |id: i64| {
        let text = format!("Message {id}");
        MessageEntry::plain(id, TdMessageSender::User(ALICE), &text, 1_797_314_300)
    };
    let mut window = Window::showing_all(TDESKTOP, (20..60).map(says).collect());
    let before = points_at(&mut window, HERS);
    window.waits(300);
    window.waits(200);
    let button = react(&window).unwrap();
    window.scrolls(before.center(), -3.0);
    let moved = window.place(HERS).unwrap().y0 - before.y0;
    assert_eq!(moved, 3.0);
    assert_eq!(react(&window).unwrap().y0 - button.y0, moved);
    // Also once the pointer is over another one
    window.scrolls(before.center(), -60.0);
    window.scrolls(before.center(), -60.0);
    window.waits(10);
    let moved = window.place(HERS).unwrap().y0 - before.y0;
    assert_eq!(moved, 123.0);
    let buttons = window.all_as_wide_as(REACT[0]).into_iter();
    let mut ways = buttons.map(|place| place.y0 - button.y0);
    assert!(ways.any(|way| way == moved));
}
