use tgrs_app::bridge::{BackendCommand, BackendEvent};
use tgrs_core::model::{MessageEntry, TdMessageSender};

use crate::app::test_support::DemoApp;

/// The app with this theme, and the first chat open.
fn themed(file: &str) -> DemoApp {
    let mut app = DemoApp::new();
    app.theme_is(file);
    app
}

/// The numbers are those of Telegram Desktop's `chat.style`.
#[test]
fn a_theme_measures_the_messages() {
    let app = themed("base = 'tdesktop'");
    let edge = app.rect_of("header")[0];
    // msgMargin and msgPadding, and two lines of normalFont
    let [x, y, _, height] = app.rect("Notice how short");
    assert_eq!((x, height), (edge + 16.0 + 11.0, 2.0 * 18.0));
    assert_eq!(y, app.rect_of("message4")[1] + 6.0 + 8.0);
    // In the same group there is no margin over a message, and historyPaddingBottom under all
    let last = app.rect_of("message5");
    assert_eq!(app.rect("render cleanly")[1], last[1] + 8.0);
    assert_eq!(app.rect_of("composer")[1], last[1] + last[3] + 8.0);
    // msgServiceMargin and msgServicePadding around a line of semiboldFont
    let [_, first, _, height] = app.rect_of("message1");
    let day = app.rect_of("message2")[1] - first - height;
    assert_eq!(day, 10.0 + 3.0 + 18.0 + 4.0 + 2.0);
}

/// Regression: the time took a line of its own, and a bubble the whole width it may have.
#[test]
fn a_theme_puts_the_time_on_the_last_line() {
    let text = |app: &DemoApp, says: &str| {
        let [_, y, width, height] = app.rect(says);
        (y + height, width)
    };
    let app = themed("");
    let widest = 430.0 - 2.0 * 11.0;
    assert_eq!(text(&app, "Notice how short").1, widest);
    assert!(app.rect_of("meta")[1] > text(&app, "Hey! Testing").0);

    let app = themed("[chat]\ntime = 'inline'\nfit_text = true");
    assert!(text(&app, "Notice how short").1 < widest);
    let [x, y, _, height] = app.rect_of("meta");
    assert_eq!(y + height, text(&app, "Hey! Testing").0);
    assert!(x > app.rect("Hey! Testing")[0] + 100.0);
}

/// Regression: bubbles had no tails but a sharper corner.
#[test]
fn a_theme_gives_the_last_bubble_of_a_group_a_tip() {
    let tips = |app: &DemoApp| {
        let elements = app.runtime.elements().into_iter();
        let tips = elements.filter(|e| e.key.as_deref() == Some("tail"));
        tips.map(|tip| tip.rect).collect::<Vec<_>>()
    };
    assert!(tips(&themed("")).is_empty());
    let app = themed("[chat]\ntail_shape = 'curve'");
    let edge = app.rect_of("header")[0];
    let tips = tips(&app);
    // Of the messages 1, 3 and 5: beside those of others, and of the user's
    assert_eq!(tips.len(), 3, "{tips:?}");
    assert_eq!((tips[0][0], tips[2][0]), (edge + 10.0, edge + 10.0));
    assert!(tips[1][0] > edge + 400.0);
    let bottom = |id: &str| app.rect_of(id)[1] + app.rect_of(id)[3] - 1.0;
    assert_eq!(tips[2][1] + tips[2][3], bottom("message5"));
}

#[test]
fn a_theme_shows_a_link_only_where_it_is() {
    let rows = |file: &str| {
        let mut app = themed(file);
        app.click("Linebender & GPUI");
        let elements = app.runtime.elements().into_iter();
        elements
            .filter(|e| e.key.as_deref() == Some("link"))
            .count()
    };
    assert_eq!(rows(""), 1);
    assert_eq!(rows("[chat]\nlink_row = false"), 0);
}

/// Regression: a hidden spoiler was a flat bar.
#[test]
fn a_cloud_over_a_spoiler_leaves_it_to_be_clicked() {
    let mut app = themed("[chat]\nspoilers = 'dust'");
    app.click("UI Design Notes");
    let [x, y, _, height] = app.rect("bold italic");
    let [_, below, ..] = app.rect("rust-lang.org");
    assert!(height > 0.0 && below >= y + height, "{y} {height} {below}");
    let shown = |app: &DemoApp| app.runtime.state.session.timeline.revealed_spoilers.len();
    assert_eq!(shown(&app), 0);
    app.click_at((x + 5.0, y + height - 5.0));
    assert_eq!(shown(&app), 1);
}

/// Regression: the time took a line of its own under reactions, which looked like buttons.
#[test]
fn a_theme_makes_reactions_pills_with_the_time_beside_them() {
    let reacted = |file: &str| {
        let mut app = themed(file);
        app.right_click("Hey! Testing");
        app.click("👍");
        (app.rect_of("👍"), app.rect_of("meta"))
    };
    let (chip, time) = reacted("");
    assert!(time[1] >= chip[1] + chip[3]);
    let (pill, time) = reacted("[chat]\nreactions = 'pills'\ntime = 'inline'");
    assert_eq!(pill[3], 22.0);
    assert!(time[0] >= pill[0] + pill[2] && time[1] + time[3] == pill[1] + pill[3]);
}

/// The numbers are those of Telegram Desktop's `info.style` and `chat.style`.
#[test]
fn a_theme_measures_the_header_and_the_composer() {
    let middle = |[x, _, width, _]: [f32; 4]| x + width / 2.0;
    let app = themed("base = 'tdesktop'");
    let [left, y, width, height] = app.rect_of("header");
    assert_eq!((y, height), (0.0, 54.0));
    assert_eq!(app.rect("online")[0], left + 17.0);
    // topBarSearch and topBarInfo, 40 wide, and topBarMenuToggle over the end of them
    let buttons = [0, 1, 2].map(|at| middle(app.rect_of(&format!("header right {at}"))));
    let edge = left + width;
    assert_eq!(buttons, [edge - 99.0, edge - 59.0, edge - 24.0]);

    let [left, y, width, height] = app.rect_of("composer");
    assert_eq!((y + height, height), (800.0, 46.0));
    // historyAttach, historyAttachEmoji and historySend are 44 wide, historySendRight beside them
    let edge = left + width;
    let button = |key: &str| middle(app.rect_of(key));
    assert_eq!(button("composer left 0"), left + 24.0);
    assert_eq!(button("composer right 0"), edge - 68.0);
    assert_eq!(button("composer right 1"), edge - 24.0);
}

/// As Telegram Desktop's `PlainShadow`, and `bottomsh` of its `historyScroll`.
#[test]
fn a_theme_puts_the_lines_of_the_bars_over_the_messages() {
    let app = themed("base = 'tdesktop'");
    let [left, _, width, _] = app.rect_of("header");
    assert_eq!(app.rect_of("edge Top"), [left, 54.0, width, 1.0]);
    assert_eq!(app.rect_of("edge Bottom"), [left, 753.0, width, 1.0]);
}

/// The numbers are those of `defaultMessageBar` and `historyPinnedShowAll`.
#[test]
fn a_theme_gives_each_pinned_message_a_part_of_the_bar() {
    let mut app = themed("base = 'tdesktop'");
    let session = &app.runtime.state.session;
    let message = |id| session.timeline.message(id).unwrap().clone();
    let pinned = [4, 2, 1].map(message).to_vec();
    session.store.set_open_chat_pinned(pinned);
    app.theme_is("base = 'tdesktop'\n[chat]\ncompact = false");
    let [left, top, width, height] = app.rect_of("pinned");
    assert_eq!((top, height), (54.0, 49.0));
    // The newest is the last
    assert_eq!(app.rect_of("part 0")[..3], [left + 11.0, top + 6.0, 2.0]);
    let [_, last, _, size] = app.rect_of("part 2");
    assert_eq!(last + size, top + 6.0 + 36.0);
    let title = app.rect("Pinned message");
    assert_eq!((title[0], title[1]), (left + 20.0, top + 6.875));
    let [x, y, w, h] = app.rect_of("all-pinned");
    assert_eq!([x, y, w, h], [left + width - 49.0, top, 49.0, 49.0]);
}

/// The app with this theme, and somebody mentions the user in the open chat and reacts there.
fn mentioned(file: &str) -> DemoApp {
    let mut app = themed(file);
    let told = mention(&app);
    app.backend_says(told);
    app
}

/// Three messages that mention the user and twelve reactions, and how the backend tells of them.
fn mention(app: &DemoApp) -> BackendEvent {
    let store = &app.runtime.state.session.store;
    let mut chats = store.chats();
    let chat = chats.get_mut(&101).unwrap();
    (chat.unread_mention_count, chat.unread_reaction_count) = (3, 12);
    BackendEvent::StoreUpdated {
        sidebar: false,
        timeline: true,
    }
}

/// The numbers are those of `historyToDown` in Telegram Desktop's `chat_helpers.style`.
#[test]
fn a_theme_says_what_the_buttons_in_the_corner_look_like() {
    let of = |app: &DemoApp, name: &str, count: &str| {
        let button = app.rect_of(name);
        let elements = app.runtime.elements().into_iter();
        let mut counts = elements.filter(|e| e.text.as_deref() == Some(count));
        let count = counts.find(|e| e.rect[0] > button[0]).unwrap().rect;
        let middle = count[0] + count[2] / 2.0 - button[0];
        (button, middle, count[1] < button[1])
    };
    let app = mentioned("base = 'tdesktop'");
    let bottom = app.rect_of("composer")[1];
    let (mention, middle, over) = of(&app, "next-mention", "3");
    let place = [1100.0 - 17.0 - 42.0, bottom - 15.0 - 42.0, 42.0, 42.0];
    assert_eq!(mention, place);
    assert!(over && (middle - 21.0).abs() < 1.0, "{middle}");
    let (reaction, middle, _) = of(&app, "next-reaction", "12");
    assert_eq!((reaction[0], reaction[1]), (place[0], place[1] - 66.0));
    assert!((middle - 21.0).abs() < 1.0, "{middle}");
    app.hides("♥");

    let app = mentioned("");
    let bottom = app.rect_of("composer")[1];
    let (mention, middle, _) = of(&app, "next-mention", "3");
    let place = [1100.0 - 16.0 - 38.0, bottom - 12.0 - 38.0, 38.0, 38.0];
    assert_eq!(mention, place);
    assert!(middle > 25.0, "in its corner: {middle}");
    app.shows(&["♥", "@"]);
}

#[test]
fn a_button_in_the_corner_goes_to_what_is_unread() {
    let mut app = mentioned("base = 'tdesktop'");
    app.sent();
    let [x, y, width, height] = app.rect_of("next-reaction");
    app.click_at((x + width / 2.0, y + height / 2.0));
    let sent = app.sent();
    let asked =
        |command: &BackendCommand| matches!(command, BackendCommand::JumpNextUnreadReaction(101));
    assert!(sent.iter().any(asked), "{sent:?}");
}

/// Selects Alice's fourth message.
fn select(app: &mut DemoApp) {
    app.right_click("Notice how short");
    app.click("Select");
}

/// The numbers are those of `msgSelectionCheck`, `msgSelectionOffset` and
/// `msgSelectionBottomSkip` in Telegram Desktop's `chat.style`.
#[test]
fn a_theme_marks_the_messages_that_are_selected() {
    let checks = |app: &DemoApp| {
        let elements = app.runtime.elements().into_iter();
        let checks = elements.filter(|e| e.key.as_deref() == Some("check"));
        checks.map(|check| check.rect).collect::<Vec<_>>()
    };
    let mut app = themed("base = 'tdesktop'");
    let (hers, own) = (app.rect("Notice how short"), app.rect("ok"));
    assert_eq!(checks(&app), Vec::<[f32; 4]>::new());
    select(&mut app);
    // Beside all of them, 14 from the edge; the line around it is outside of the 20
    let shown = checks(&app);
    assert_eq!(shown.len(), 5);
    let beside = shown.iter().all(|&[x, _, width, height]| {
        (x, width, height) == (1100.0 - 14.0 - 20.0 - 1.0, 22.0, 22.0)
    });
    assert!(beside, "{shown:?}");
    let [_, y, _, height] = app.rect_of("message4");
    let bubble = y + height;
    assert!(
        shown
            .iter()
            .any(|check| check[1] + 21.0 == bubble - 5.0 - 2.0),
        "{shown:?}"
    );
    // They have their room beside the user's own messages
    assert_eq!(app.rect("Notice how short"), hers);
    assert_eq!(app.rect("ok")[0], own[0] - (43.0 - 16.0));
    // A press there selects as well
    let [x, y, ..] = shown[2];
    app.click_at((x + 11.0, y + 11.0));
    assert_eq!(app.runtime.state.session.timeline.selected.len(), 2);

    // Rows have their color all over otherwise, and nothing moves
    let mut app = themed("");
    let own = app.rect("ok");
    select(&mut app);
    assert_eq!((checks(&app).len(), app.rect("ok")), (0, own));
}

/// The numbers are those of `topBarActionSkip` and `defaultActiveButton`.
#[test]
fn a_theme_says_what_the_buttons_for_selected_messages_look_like() {
    let mut app = themed("base = 'tdesktop'");
    select(&mut app);
    app.click("ok");
    app.shows(&["FORWARD", "DELETE", "CANCEL"]);
    app.hides("Copy");
    let [left, _, width, _] = app.rect_of("selection");
    let [forward, delete, cancel] = ["forward", "delete", "cancel"].map(|key| app.rect_of(key));
    assert_eq!(
        (forward[0], forward[1], forward[3]),
        (left + 10.0, 10.0, 34.0)
    );
    assert_eq!(delete[0], forward[0] + forward[2] + 10.0);
    assert_eq!(cancel[0] + cancel[2], left + width - 10.0);
    app.click("CANCEL");
    assert!(app.runtime.state.session.timeline.selected.is_empty());
    app.shows(&["online"]);

    let mut app = themed("");
    select(&mut app);
    app.shows(&["Forward (1)", "Copy (1)", "Delete (1)", "Cancel"]);
}

/// As `TopBarWidget`, `Message::draw` and `CornerButtons` move in Telegram Desktop.
#[test]
fn a_theme_slides_what_is_only_there_at_times() {
    let keys = ["selection", "header", "check", "ok"];
    let begins = |file: &str| {
        let mut app = themed(file);
        app.right_click("Notice how short");
        let ways = app.click_meanwhile("Select", keys);
        (app, ways)
    };
    let there = Some(((0.0, 0.0), false));
    // The user's own makes this much room
    let aside = 16.0 - 43.0;
    let (_, ways) = begins("base = 'tdesktop'\n[motion]\nchat = 'plain'");
    assert_eq!((ways[0], ways[2]), (there, there));
    assert_eq!(ways[3], Some(((aside, 0.0), false)));

    let (mut app, ways) = begins("base = 'tdesktop'");
    let [Some(bar), Some(header), Some(mark), Some(own)] = ways else {
        panic!("{ways:?}");
    };
    let ((x, y), leaves) = bar;
    assert!(x == 0.0 && -54.0 < y && y < 0.0 && !leaves, "{bar:?}");
    // The header is right under it
    assert_eq!(header, ((0.0, y + 54.0), true));
    let ((x, y), leaves) = mark;
    assert!(0.0 < x && x < 15.0 && y == 0.0 && !leaves, "{mark:?}");
    let ((x, y), _) = own;
    assert!(aside < x && x < 0.0 && y == 0.0, "{own:?}");

    let ways = app.click_meanwhile("CANCEL", keys);
    let [
        Some((bar, true)),
        Some((header, false)),
        Some((mark, true)),
        _,
    ] = ways
    else {
        panic!("{ways:?}");
    };
    assert!(
        bar.1 < 0.0 && header.1 == bar.1 + 54.0,
        "{bar:?} {header:?}"
    );
    assert!(mark.0 > 0.0, "{mark:?}");

    // The buttons over the corner come from the side
    let told = mention(&app);
    let ways = app.meanwhile(told, ["next-mention", "next-reaction"]);
    let [Some(((x, 0.0), false)), Some((other, false))] = ways else {
        panic!("{ways:?}");
    };
    assert!(0.0 < x && x < 42.0 + 17.0 && other == (x, 0.0), "{ways:?}");
}

/// 480 is Telegram Desktop's `historyToDownShownAfter`.
#[test]
fn a_theme_says_when_the_button_to_the_end_comes() {
    let line = |id| MessageEntry::plain(id, TdMessageSender::User(2), "A line", 1_797_314_300);
    let of = |theme: &str| DemoApp::showing(theme, (90..140).map(line).collect());
    let is_there = |app: &DemoApp| {
        let mut elements = app.runtime.elements().into_iter();
        elements.any(|e| e.key.as_deref() == Some("down"))
    };
    let unread = |app: &mut DemoApp, count| {
        let store = &app.runtime.state.session.store;
        store.chats().get_mut(&101).unwrap().unread_count = count;
        app.backend_says(BackendEvent::StoreUpdated {
            sidebar: false,
            timeline: true,
        });
        app.settle();
    };
    let scrolled = |theme: &str, by: f32| {
        let mut app = of(theme);
        unread(&mut app, 0);
        app.wheel((700.0, 400.0), by);
        app.settle();
        app
    };
    assert!(!is_there(&scrolled("", 20.0)));
    assert!(is_there(&scrolled("", 30.0)));
    assert!(is_there(&scrolled("base = 'tdesktop'", 490.0)));
    let mut app = scrolled("base = 'tdesktop'", 470.0);
    assert!(!is_there(&app));
    // At once while there is something to read under what is seen
    unread(&mut app, 1);
    assert!(is_there(&app));
    unread(&mut app, 0);
    assert!(!is_there(&app));
}

/// As `CornerButtons` of Telegram Desktop: that to the bottom comes from there, and the others
/// make room for it.
#[test]
fn a_theme_slides_the_button_to_the_bottom_from_there() {
    let line = |id| MessageEntry::plain(id, TdMessageSender::User(2), "A line", 1_797_314_300);
    let mut app = DemoApp::showing("base = 'tdesktop'", (90..140).map(line).collect());
    let told = mention(&app);
    app.backend_says(told);
    let names = ["down", "next-mention"];
    let ways = app.wheel_meanwhile((700.0, 400.0), 900.0, names);
    let [Some(((0.0, down), false)), Some(((0.0, other), false))] = ways else {
        panic!("{ways:?}");
    };
    assert!(0.0 < down && down < 42.0 + 15.0, "{ways:?}");
    assert!(0.0 < other && other < 42.0 + 15.0, "{ways:?}");
}
