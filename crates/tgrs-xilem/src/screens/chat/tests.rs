use tgrs_app::{
    bridge::{BackendCommand, BackendEvent},
    session::{Action, MessageOp, Open, timeline::TimelineRow, view_model::chat::RowVm},
};
#[cfg(feature = "bot-keyboards")]
use tgrs_client::model::{InlineButton, InlineButtonAction, ReplyMarkup};
use tgrs_client::model::{MessageEntry, TdMessageSender};
use xilem::masonry::kurbo::{Point, Rect};

use crate::test_support::Window;

/// The first message she wrote.
const HERS: i64 = 1;
const THEME: &str = "base = \"tdesktop\"";
/// In so many milliseconds, what comes and goes with it is where it goes.
const SLID: u64 = 250;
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
fn nothing_is_kept_of_what_is_gone() {
    let mut window = themed(THEME);
    window.asks_for_menu_of("Hey! Testing");
    let heard = window.heard();
    window.escapes();
    window.clicks("UI Design Notes");
    let (gone, kept) = window.gone(&heard);
    assert!(gone > 0);
    assert_eq!(kept, 0, "of {gone}");
}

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

/// Regression: the notice took the clicks on what is behind it, and the space under it those on
/// what is there.
#[test]
fn a_notice_takes_no_clicks() {
    for under in [false, true] {
        let mut window = themed("");
        window.act(Action::Open(Open::PinnedMessages));
        let notice = window.place("Theme applied").unwrap().center();
        let place = if under {
            (notice.x, 795.0).into()
        } else {
            notice
        };
        window.clicks_at(place);
        assert!(window.place("Pinned messages").is_none(), "{under}");
    }
}

#[test]
fn a_notice_fades_if_the_theme_says_so() {
    for fades in [false, true] {
        let notices = if fades { "fade" } else { "pop" };
        let mut window = themed(&format!("[motion]\nnotices = '{notices}'"));
        let notice = window.place("Theme applied").unwrap();
        // Between its edge and its words
        let beside = Rect::new(notice.x0 + 18.0, notice.y0, notice.x0 + 19.0, notice.y1);
        let looks = |window: &mut Window| window.row(beside)[0];
        window.waits(300);
        let there = looks(&mut window);
        window.state.session.status = None;
        window.act(Action::SetComposerText(String::new()));
        window.waits(500);
        let words = window.place("Theme applied");
        assert_eq!(words.is_some(), fades, "{notices}");
        let going = looks(&mut window);
        assert_ne!(going, there, "{notices}");
        window.waits(700);
        assert_eq!(window.place("Theme applied"), None);
        assert_eq!(looks(&mut window) != going, fades, "{notices}");
    }
}

#[test]
fn what_is_unread_is_told_in_the_corner() {
    let mut window = themed("");
    window.has_no_backend();
    window.state.seen_from = 1;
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

/// Alice's chat with this theme, where somebody mentions the user and reacts.
fn mentioned(theme: &str) -> Window {
    let mut window = Window::with_chats();
    window.theme_is(theme);
    window.clicks("Alice");
    window.has_no_backend();
    let store = &window.state.session.store;
    let mut chats = store.chats();
    let chat = chats.get_mut(&101).unwrap();
    (chat.unread_mention_count, chat.unread_reaction_count) = (3, 12);
    drop(chats);
    window.act(Action::Backend(BackendEvent::StoreUpdated {
        sidebar: false,
        timeline: true,
    }));
    window.waits(SLID);
    window.asked();
    window
}

/// The numbers are those of `historyToDown` in Telegram Desktop's `chat_helpers.style`.
#[test]
fn a_theme_says_what_the_buttons_in_the_corner_look_like() {
    // The lowest button this large, and the middle of `count` on it
    let of = |window: &Window, size: f64, count: &str| {
        let buttons = window.buttons().into_iter();
        let mut round: Vec<_> = buttons
            .filter(|at| (at.width(), at.height()) == (size, size) && at.x0 > 1200.0)
            .collect();
        round.sort_by(|a, b| b.y0.total_cmp(&a.y0));
        let texts = window.texts().into_iter();
        let mut counts = texts.filter(|(says, at)| says == count && at.x0 > 1200.0);
        (round, counts.next().unwrap().1.center())
    };
    let window = mentioned("base = 'tdesktop'");
    let (buttons, count) = of(&window, 42.0, "3");
    let [mention, reaction] = buttons[..] else {
        panic!("{buttons:?}")
    };
    // The composer is 46 high
    let corner = Point::new(1280.0 - 17.0, 800.0 - 46.0 - 15.0);
    assert_eq!(Point::new(mention.x1, mention.y1), corner);
    assert_eq!(reaction.y1, mention.y1 - 66.0);
    assert!((count.x - mention.center().x).abs() <= 1.0);
    assert!(count.y < mention.y0);
    assert!(window.place("♥").is_none());

    let window = mentioned("");
    let (buttons, count) = of(&window, 38.0, "12");
    let [_, reaction] = buttons[..] else {
        panic!("{buttons:?}")
    };
    assert_eq!(reaction.x1, 1280.0 - 16.0);
    assert!(count.x > reaction.center().x + 5.0, "in its corner");
    assert!(window.place("♥").is_some());
}

/// Regression: what is around the upper one stayed at the place of the lower one, and took the
/// presses on it.
#[test]
fn every_button_in_the_corner_hears_of_a_press() {
    for theme in ["", "base = 'tdesktop'"] {
        let mut window = mentioned(theme);
        for (count, asks) in [
            ("3", BackendCommand::JumpNextUnreadMention(101)),
            ("12", BackendCommand::JumpNextUnreadReaction(101)),
        ] {
            let mut texts = window.texts().into_iter();
            let count = texts.find(|(says, at)| says == count && at.x0 > 1200.0);
            let count = count.unwrap().1.center();
            let near = |at: &Rect| at.x0 > 1200.0 && (at.y0 - count.y).abs() < 15.0;
            let button = window.buttons().into_iter().rfind(near).unwrap();
            // Its middle, its edge, and where the count is over it
            let edge = Point::new(button.x1 - 4.0, button.center().y);
            let on_count = Point::new(count.x.min(button.x1 - 8.0), button.y0 + 6.0);
            for place in [button.center(), edge, on_count] {
                window.clicks_at(place);
                let asked = window.asked();
                assert_eq!(asked.len(), 1, "{place} in {theme:?}");
                assert_eq!(format!("{:?}", asked[0]), format!("{asks:?}"));
            }
        }
    }
}

/// How wide the mark of a selected message is: its line is on the edge of
/// the circle.
const MARK: f64 = 20.0 + 2.0;

/// Where the marks of selected messages are, that of the newest one first.
fn marks(window: &Window) -> Vec<Rect> {
    let mut marks = window.all_as_wide_as(MARK);
    marks.retain(|place| place.x0 > 1200.0);
    marks
}

/// The numbers are those of `msgSelectionCheck`, `msgSelectionOffset` and
/// `msgSelectionBottomSkip` in Telegram Desktop's `chat.style`.
#[test]
fn a_theme_marks_the_messages_that_are_selected() {
    let select = |window: &mut Window| {
        window.act(Action::ToggleSelect(4));
        window.waits(SLID);
    };
    let own = |window: &Window| {
        let mut texts = window.texts().into_iter();
        texts.find(|(says, _)| says == "ok").unwrap().1.x0
    };
    let right = 1280.0 - 14.0 + 1.0;
    let mut window = themed(THEME);
    let before = (own(&window), window.place("Notice how short"));
    assert_eq!(marks(&window), []);
    select(&mut window);
    let shown = marks(&window)[0];
    let bottom = 800.0 - 46.0 - 8.0 - 2.0;
    assert_eq!((shown.x1, shown.y1), (right, bottom - 5.0 + 1.0));
    assert_eq!(shown.height(), MARK);
    // They have their room beside the user's own messages
    let after = (own(&window), window.place("Notice how short"));
    assert_eq!(after, (before.0 - (43.0 - 16.0), before.1));
    // A press on that of the last message selects it as well, and takes it back
    let selected = |window: &Window| window.state.session.timeline.selected_ids();
    let on_check = Point::new(1280.0 - 24.0, bottom - 5.0 - 10.0);
    window.clicks_at(on_check);
    assert_eq!(selected(&window), [4, 5]);
    window.clicks_at(on_check);
    assert_eq!(selected(&window), [4]);

    // Rows have their color all over otherwise, and nothing moves
    let mut window = themed("");
    let before = own(&window);
    select(&mut window);
    assert_eq!((marks(&window), own(&window)), (Vec::new(), before));
}

/// Where the words of the selection's bar are, those of the header, the newest mark and the
/// user's own message: how far down or to the right.
fn sliding(window: &Window) -> [Option<f64>; 4] {
    let mut texts = window.texts().into_iter();
    let own = texts.find(|(says, _)| says == "ok").unwrap().1.x0;
    let down = |text: &str| window.place(text).map(|place| place.y0);
    let mark = marks(window).first().map(|place| place.x0);
    [down("CANCEL"), down("online"), mark, Some(own)]
}

#[test]
fn a_theme_slides_what_is_only_there_at_times() {
    let mut window = themed("base = 'tdesktop'\n[motion]\nchat = 'plain'");
    let [_, header, _, own] = sliding(&window);
    window.act(Action::ToggleSelect(4));
    let there = sliding(&window);
    assert!(there[0].is_some() && there[1].is_none(), "{there:?}");

    let mut window = themed(THEME);
    window.act(Action::ToggleSelect(4));
    let bar = there[0].unwrap();
    let began = [Some(bar - 54.0), header, there[2].map(|x| x + 15.0), own];
    assert_eq!(sliding(&window), began);
    // All of it is on its way, and the header is right under the bar
    let between = |now: [Option<f64>; 4]| {
        let [Some(over), Some(under), Some(mark), Some(own)] = now else {
            panic!("{now:?}");
        };
        let (way, aside) = (bar - over, mark - there[2].unwrap());
        assert!(0.0 < way && way < 54.0, "{now:?}");
        assert!((header.unwrap() + 54.0 - way - under).abs() < 0.01);
        assert!(0.0 < aside && aside < 15.0, "{now:?}");
        assert!(there[3].unwrap() < own && own < began[3].unwrap());
    };
    window.waits(60);
    between(sliding(&window));
    window.waits(SLID);
    assert_eq!(sliding(&window), there);

    window.clicks("CANCEL");
    window.waits(60);
    between(sliding(&window));
    window.waits(SLID);
    assert_eq!(sliding(&window), [None, header, None, own]);
}

/// 480 is Telegram Desktop's `historyToDownShownAfter`.
#[test]
fn a_theme_says_when_the_button_to_the_end_comes() {
    let line = |id| MessageEntry::plain(id, TdMessageSender::User(2), "A line", 1_797_314_300);
    let is_there = |window: &Window, size: f64| {
        let corner = Rect::new(1200.0, 650.0, 1280.0, 750.0);
        let mut buttons = window.buttons().into_iter();
        buttons.any(|at| at.size() == (size, size).into() && corner.contains(at.center()))
    };
    for (theme, size, near, away) in [("", 38.0, 10.0, 70.0), (THEME, 42.0, 440.0, 90.0)] {
        let mut window = Window::showing_all(theme, (90..140).map(line).collect());
        let chats = window.state.session.store.clone();
        let unread = |window: &mut Window, count| {
            chats.chats().get_mut(&101).unwrap().unread_count = count;
            window.act(Action::SetComposerText(String::new()));
        };
        unread(&mut window, 0);
        window.scrolls((700.0, 400.0).into(), -near);
        window.waits(SLID);
        assert!(!is_there(&window, size), "{theme}");
        // At once while there is something to read under what is seen
        unread(&mut window, i32::from(near > 24.0));
        window.waits(SLID);
        assert_eq!(is_there(&window, size), near > 24.0, "{theme}");
        unread(&mut window, 0);
        window.scrolls((700.0, 400.0).into(), -away);
        window.waits(SLID);
        assert!(is_there(&window, size), "{theme}");
    }
}

#[test]
fn a_theme_slides_the_buttons_over_the_corner() {
    let buttons = |window: &Window| {
        let buttons = window.buttons().into_iter();
        let mut round: Vec<_> = buttons
            .filter(|at| (at.width(), at.height()) == (42.0, 42.0) && at.y0 > 400.0)
            .map(|at| (at.x0, at.y0))
            .collect();
        round.sort_by(|a, b| b.1.total_cmp(&a.1));
        round
    };
    let mut window = mentioned(THEME);
    let [mention, reaction] = buttons(&window)[..] else {
        panic!("{:?}", buttons(&window))
    };
    window.state.seen_from = 1;
    let mut chats = window.state.session.store.chats();
    chats.get_mut(&101).unwrap().unread_count = 1;
    drop(chats);
    window.act(Action::SetComposerText(String::new()));
    // It comes from below, out of sight, and they make way for it
    let began = [(mention.0, mention.1 + 42.0 + 15.0), mention, reaction];
    assert_eq!(buttons(&window), began);
    window.waits(60);
    let [down, above, highest] = buttons(&window)[..] else {
        panic!("{:?}", buttons(&window))
    };
    assert!(mention.1 < down.1 && down.1 < began[0].1, "{down:?}");
    assert!(
        reaction.1 < above.1 && above.1 < mention.1,
        "{above:?} {mention:?}"
    );
    assert!((above.1 - highest.1 - 66.0).abs() < 0.01);
    window.waits(SLID);
    let there = [mention, reaction, (reaction.0, reaction.1 - 66.0)];
    assert_eq!(buttons(&window), there);

    // The others go to the side
    let store = &window.state.session.store;
    let mut chats = store.chats();
    chats.get_mut(&101).unwrap().unread_mention_count = 0;
    drop(chats);
    window.act(Action::SetComposerText(String::new()));
    window.waits(60);
    let [down, leaves, highest] = buttons(&window)[..] else {
        panic!("{:?}", buttons(&window))
    };
    assert_eq!((down, leaves.1), (there[0], there[1].1));
    assert!(there[1].0 < leaves.0 && leaves.0 < 1280.0, "{leaves:?}");
    assert!(there[2].1 < highest.1 && highest.1 < there[1].1);
    window.waits(SLID);
    assert_eq!(buttons(&window), there[..2]);
}

#[cfg(feature = "bot-keyboards")]
#[test]
fn the_mark_is_beside_the_bubble_and_not_beside_its_buttons() {
    let button = InlineButton {
        text: "Yes".to_owned(),
        action: InlineButtonAction::Callback(vec![1]),
    };
    let asks = MessageEntry::plain(90, TdMessageSender::User(101), "Well?", 1_797_314_300);
    let rows = ReplyMarkup::InlineKeyboard(vec![vec![button]]);
    let mut window = Window::showing(THEME, asks.with_reply_markup(Some(rows)));
    window.act(Action::ToggleSelect(90));
    let mark = marks(&window)[0];
    // msgPadding is under the text
    let bubble = window.place("Well?").unwrap().y1 + 8.0;
    assert_eq!(mark.y1, bubble - 5.0 + 1.0);
    assert!(window.place("Yes").unwrap().y0 > bubble);
}

/// The numbers are those of `topBarActionSkip` and `defaultActiveButton`.
#[test]
fn a_theme_says_what_the_buttons_for_selected_messages_look_like() {
    let mut window = themed(THEME);
    window.act(Action::ToggleSelect(4));
    window.waits(SLID);
    let says = |text: &str| window.place(text).unwrap();
    let (forward, delete, cancel) = (says("FORWARD"), says("DELETE"), says("CANCEL"));
    assert_eq!(forward.x0, LEFT + 10.0 + 17.0);
    // How many follows after what it does
    let texts = window.texts().into_iter();
    let mut counts = texts.filter(|(says, at)| says == "1" && at.y1 < 54.0 && at.x0 > LEFT);
    let (_, count) = counts.next().unwrap();
    assert_eq!(count.x0, forward.x1 + 7.0);
    assert_eq!(delete.x0, count.x1 + 17.0 + 10.0 + 17.0);
    assert_eq!(cancel.x1, 1280.0 - 10.0 - 9.0);
    assert!(window.place("Copy").is_none());
    window.clicks("CANCEL");
    assert!(window.state.session.timeline.selected.is_empty());

    let mut window = themed("");
    window.act(Action::ToggleSelect(4));
    for text in ["Forward (1)", "Copy (1)", "Delete (1)", "Cancel"] {
        assert!(window.place(text).is_some(), "{text}");
    }
}
