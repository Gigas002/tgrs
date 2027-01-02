use std::time::Duration;

use tgrs_app::bridge::BackendCommand;
use tgrs_core::model::{MessageEntry, TdMessageSender};

use crate::app::test_support::DemoApp;

const ALICE: i64 = 101;
const ME: i64 = 1;
const TDESKTOP: &str = "base = 'tdesktop'";

/// What somebody says at the top of the demo's group.
const WELCOME: &str = "text-10";

/// The app with a message that `sender` sent at the end of a chat.
fn showing(theme: &str, sender: i64) -> DemoApp {
    let sender = TdMessageSender::User(sender);
    let words = MessageEntry::plain(90, sender, "Look here", 1_797_314_300);
    DemoApp::showing(theme, vec![words])
}

/// The keys of these there are.
fn shown(app: &DemoApp) -> Vec<String> {
    let keys = app.runtime.elements().into_iter().filter_map(|e| e.key);
    let keys = keys.filter(|key| ["answer", "react"].contains(&&**key));
    keys.collect()
}

/// The middle of what has the key `key`.
fn middle(app: &DemoApp, key: &str) -> (f32, f32) {
    let [x, y, width, height] = app.rect_of(key);
    (x + width / 2.0, y + height / 2.0)
}

fn waits(app: &mut DemoApp, ms: u64) {
    app.wait(Duration::from_millis(ms));
}

/// The numbers are those of `reactionCorner` and `replyCorner` in `chat.style`.
#[test]
fn a_message_under_the_pointer_has_buttons_to_reply_and_to_react() {
    let mut app = DemoApp::in_chat("Linebender & GPUI");
    app.theme_is(TDESKTOP);
    assert!(shown(&app).is_empty());
    app.point_at(middle(&app, WELCOME));
    assert_eq!(shown(&app), ["answer"]);
    waits(&mut app, 300);
    assert_eq!(shown(&app), ["answer", "react"]);

    let [_, _, wide, high] = app.rect_of("answer");
    assert_eq!(high, 20.0);
    let [x, y, ..] = app.rect_of("react");
    let reply = app.rect_of("answer");
    // Its middle is as far before the end of the other one as it is wide
    assert!((reply[0] + wide * 1.5 - x - 36.0).abs() < 0.02);
    // Both are out of the bubble
    let text = app.rect_of(WELCOME);
    assert!(reply[1] < text[1] - 8.0 && y + 32.0 > text[1] + text[3] + 8.0);

    // They stay a moment after the pointer has left
    app.point_at((5.0, 5.0));
    waits(&mut app, 200);
    assert_eq!(shown(&app), ["answer", "react"]);
    waits(&mut app, 100);
    waits(&mut app, 200);
    assert!(shown(&app).is_empty());

    app.point_at(middle(&app, WELCOME));
    app.click_at(app.place("Reply"));
    let reply = app.runtime.state.session.composer.reply_to.as_ref();
    assert_eq!(reply.map(|reply| reply.0), Some(10));
}

#[test]
fn the_button_to_react_opens_to_more_reactions() {
    let mut app = showing(TDESKTOP, ALICE);
    app.point_at(app.place("Look here"));
    waits(&mut app, 300);
    let [x, y, ..] = app.rect_of("react");
    let button = (x + 18.0, y + 16.0);
    app.point_at(button);
    waits(&mut app, 300);
    // Over it, where the list ends under it
    assert_eq!(app.rect_of("up"), [x, y - 100.0, 36.0, 132.0]);
    let [_, second, ..] = app.rect_of("👎");
    let [_, third, ..] = app.rect_of("❤️");
    assert_eq!((second, third), (y - 28.0, y - 56.0));

    // The others are found with the wheel
    app.sent();
    app.wheel(button, 1000.0);
    waits(&mut app, 500);
    let [_, last, ..] = app.rect_of("😁");
    assert_eq!(last, y - 100.0 + 4.0);
    app.click_at((button.0, last + 14.0));
    let asked = app.sent();
    let reacts = |command: &BackendCommand| {
        matches!(command, BackendCommand::SetReaction { message_id: 90, .. })
    };
    assert!(asked.iter().any(reacts), "{asked:?}");
    waits(&mut app, 200);
    assert!(!shown(&app).contains(&"react".to_owned()));
}

#[test]
fn own_messages_have_that_at_their_left() {
    let mut app = showing(TDESKTOP, ME);
    let [left, ..] = app.rect("Look here");
    app.point_at(app.place("Look here"));
    waits(&mut app, 300);
    assert_eq!(shown(&app), ["react"]);
    let [x, ..] = app.rect_of("react");
    assert_eq!(x + 18.0, left - 11.0 - 7.0);
}

#[test]
fn a_theme_goes_without_them() {
    let mut app = showing("", ALICE);
    app.point_at(app.place("Look here"));
    waits(&mut app, 300);
    assert!(shown(&app).is_empty());
}

/// As in `UnwrappedMedia::reactionButtonCenterOverride`.
#[test]
fn what_has_no_bubble_has_the_button_to_react_on_it() {
    for sender in [ALICE, ME] {
        let from = TdMessageSender::User(sender);
        let emoji = MessageEntry::plain(90, from, "👍", 1_797_314_300);
        let mut app = DemoApp::showing(TDESKTOP, vec![emoji]);
        let [x, y, width, height] = app.rect_of("emoji");
        app.point_at((x + 10.0, y + 10.0));
        waits(&mut app, 300);
        assert_eq!(shown(&app), ["react"]);
        let [left, top, wide, _] = app.rect_of("react");
        assert_eq!(top, y + height - 25.0);
        let right = if sender == ME {
            // The time is there
            let times = app.runtime.elements().into_iter();
            let on_it = |rect: &[f32; 4]| rect[1] >= y && rect[0] < x + width;
            let times = times.filter(|e| e.key.as_deref() == Some("meta"));
            times.map(|e| e.rect).find(on_it).unwrap()[0]
        } else {
            x + width
        };
        assert!((left + wide - right).abs() < 0.02, "{left} {wide} {right}");
    }
}
