use tgrs_app::{bridge::BackendCommand, session::Menu};
use xilem::masonry::kurbo::Rect;

use crate::test_support::Window;

/// Alice's chat with this theme.
fn themed(theme: &str) -> Window {
    let mut window = Window::with_chats();
    window.theme_is(theme);
    window.clicks("Alice");
    window
}

/// Where the chat begins.
const LEFT: f64 = 300.0;

/// What is said in the chat.
fn texts(window: &Window) -> impl Iterator<Item = (String, Rect)> {
    let texts = window.texts().into_iter();
    texts.filter(|(_, place)| place.x0 > LEFT)
}

/// Where what says `text` is.
fn place(window: &Window, text: &str) -> Rect {
    let place = texts(window).find(|(says, _)| says.contains(text));
    let place = place.map(|(_, place)| place);
    place.unwrap_or_else(|| panic!("{text:?} isn't in {:#?}", window.texts()))
}

/// Where the first time after what says `text` is.
fn time_of(window: &Window, text: &str) -> Rect {
    let mut after = texts(window)
        .skip_while(|(says, _)| !says.contains(text))
        .skip(1);
    let is_time = |says: &str| says.len() == 5 && says.as_bytes()[2] == b':';
    let time = after.find(|(says, _)| is_time(says));
    time.expect("every message has a time").1
}

/// The numbers are those of Telegram Desktop's `chat.style`.
#[test]
fn a_theme_measures_the_messages() {
    let window = themed("base = 'tdesktop'");
    // msgMargin and msgPadding, and two lines of normalFont
    let text = place(&window, "Notice how short");
    assert_eq!((text.x0, text.height()), (LEFT + 16.0 + 11.0, 2.0 * 18.0));
    // msgPadding under and over, and msgMargin of a message in a group
    let next = place(&window, "render cleanly");
    assert_eq!(next.y0 - text.y1, 8.0 + 8.0 + 2.0);
    // historyPaddingBottom under all; the composer is 46 high
    assert_eq!(next.y1, 800.0 - 46.0 - 8.0 - 2.0 - 8.0);
}

#[test]
fn a_theme_puts_the_time_on_the_last_line() {
    let widest = 430.0 - 2.0 * 11.0;
    let window = themed("");
    assert_eq!(place(&window, "Notice how short").width(), widest);
    let text = place(&window, "Hey! Testing");
    assert!(time_of(&window, "Hey! Testing").y0 > text.y1);

    let window = themed("[chat]\ntime = 'inline'\nfit_text = true");
    assert!(place(&window, "Notice how short").width() < widest);
    let text = place(&window, "Hey! Testing");
    let time = time_of(&window, "Hey! Testing");
    assert_eq!((time.x1, time.y1), (text.x1, text.y1));
}

#[test]
fn a_theme_says_where_names_are() {
    let names = |theme: &str| {
        let window = themed(theme);
        // Beside the one of the chat
        texts(&window).filter(|(says, _)| says == "Alice").count() - 1
    };
    assert_eq!(names(""), 2);
    assert_eq!(names("[chat]\nsender_names = 'groups'"), 0);
}

#[test]
fn a_theme_shows_a_link_only_where_it_is() {
    let rows = |theme: &str| {
        let mut window = themed(theme);
        window.clicks("Linebender & GPUI");
        let texts = texts(&window);
        let alone = |says: &str| says == "https://www.rust-lang.org";
        texts.filter(|(says, _)| alone(says)).count()
    };
    assert_eq!(rows(""), 1);
    assert_eq!(rows("[chat]\nlink_row = false"), 0);
}

#[test]
fn a_press_on_a_quote_is_not_one_on_the_message() {
    let mut window = themed("");
    window.clicks("Linebender & GPUI");
    let quoted = place(&window, "Message");
    let edge = quoted.origin() - (4.0, 0.0);
    window.clicks_at(edge);
    assert!(window.state.session.timeline.selected.is_empty());
    // It goes to what is quoted
    assert!(window.state.session.timeline.highlighted.is_some());
}

/// A cloud over hidden text leaves it to be clicked.
#[test]
fn a_spoiler_can_be_shown() {
    let mut window = themed("[chat]\nspoilers = 'dust'");
    window.clicks("UI Design Notes");
    let text = place(&window, "bold italic");
    let shown = |window: &Window| window.state.session.timeline.revealed_spoilers.len();
    assert_eq!(shown(&window), 0);
    window.clicks_at((text.x0 + 5.0, text.y1 - 5.0).into());
    assert_eq!(shown(&window), 1);
}

#[test]
fn a_theme_makes_reactions_pills_with_the_time_beside_them() {
    let reacted = |theme: &str| {
        let mut window = themed(theme);
        window.clicks("UI Design Notes");
        let text = "Night theme palette";
        (place(&window, text), time_of(&window, text))
    };
    let (text, time) = reacted("");
    assert!(time.y0 > text.y1 + 20.0);
    let (text, time) = reacted("[chat]\nreactions = 'pills'\ntime = 'inline'");
    assert!(
        time.y0 > text.y1 && time.y1 < text.y1 + 30.0,
        "{text:?} {time:?}"
    );
}

#[test]
fn a_reaction_can_be_taken_back() {
    let mut window = themed("");
    window.clicks("UI Design Notes");
    window.clicks("🔥 1");
    assert!(window.place("🔥").is_none());
}

#[test]
fn a_card_opens_its_link() {
    let mut window = themed("");
    window.clicks("UI Design Notes");
    window.has_no_backend();
    window.clicks("Rust Programming Language");
    let asked = window.asked();
    let opens = |command: &BackendCommand| matches!(command, BackendCommand::OpenUrl(_));
    assert!(asked.iter().any(opens), "{asked:?}");
}

#[test]
fn the_right_button_opens_the_menu_of_a_message() {
    let mut window = themed("");
    window.asks_for_menu_of("Hey! Testing");
    let menu = Some(Menu::Message {
        chat_id: 101,
        message_id: 1,
    });
    assert_eq!(window.state.session.menu, menu);
}
