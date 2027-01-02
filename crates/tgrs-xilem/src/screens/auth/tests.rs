use tgrs_app::{
    bridge::{AuthAnswer, AuthPrompt, BackendCommand, BackendEvent},
    session::Action,
};
use tgrs_client::{ConnectionState, LoginDetails};

use xilem::masonry::kurbo::Point;

use crate::{state::XEvent, test_support::Window};

#[test]
fn a_name_is_typed_and_sent() {
    let mut window = Window::signing_in(AuthPrompt::Registration);
    window.types("Ann");
    window.clicks("Continue");
    let asked = window.asked();
    let [BackendCommand::Auth(AuthAnswer::Registration(name, _))] = &asked[..] else {
        panic!("{asked:?}");
    };
    assert_eq!(name, "Ann");
}

/// The step that shows a QR code.
fn code() -> AuthPrompt {
    AuthPrompt::QrCode {
        link: "tg://login?token=AQIDBAUGBwgJCgsMDQ4PEBESExQVFhcYGRobHB0eHyA".to_owned(),
    }
}

#[test]
fn everything_said_on_the_card_is_inside_of_it() {
    for prompt in [
        AuthPrompt::Login,
        code(),
        AuthPrompt::EmailAddress,
        AuthPrompt::Password,
        AuthPrompt::Registration,
    ] {
        let window = Window::signing_in(prompt);
        let inner = window.as_wide_as(440.0).unwrap().inset(-24.0);
        let texts = window.texts();
        // Heights are rounded, to at most a pixel more
        let around = inner.inflate(0.0, 1.0);
        for (text, place) in &texts {
            assert_eq!(place.union(around), around, "{text}");
        }
        // It is as high as they need, and no higher
        assert!(texts.iter().any(|(_, place)| inner.y1 - place.y1 <= 1.0));
    }
}

#[test]
fn the_countries_leave_the_number_in_sight() {
    let mut window = Window::signing_in(AuthPrompt::Login);
    window.act(Action::AuthUsePhone);
    let before = window.place("Continue").unwrap();
    window.clicks("Choose country");
    let after = window.place("Continue").unwrap();
    assert!(after.y0 > before.y0 && after.y1 < 800.0, "{after:?}");
    assert!(window.place("Search country").unwrap().y0 > 0.0);
}

#[test]
fn a_password_can_not_be_read() {
    let looks = |prompt: AuthPrompt, text: &str| {
        let mut window = Window::signing_in(prompt);
        window.types(text);
        window.picture()
    };
    let same = |prompt: AuthPrompt| looks(prompt.clone(), "iii") == looks(prompt, "WWW");
    assert!(same(AuthPrompt::Password));
    assert!(!same(AuthPrompt::EmailAddress));
}

#[test]
fn the_eye_shows_the_password_and_hides_it() {
    let mut window = Window::signing_in(AuthPrompt::Password);
    let field = window.place("Password").unwrap();
    let card = window.as_wide_as(440.0).unwrap();
    let eye = Point::new(card.x1 - 41.0, field.center().y);
    window.types("secret");
    let hidden = window.picture();
    window.clicks_at(eye);
    assert!(window.state.show_secret);
    assert_ne!(window.picture(), hidden);
    window.clicks_at(eye);
    assert!(!window.state.show_secret);
    window.theme_is("[forms]\nreveal = false");
    window.clicks_at(eye);
    assert!(!window.state.show_secret);
}

#[test]
fn a_field_over_a_line_says_above_what_it_is_for() {
    let mut window = Window::signing_in(AuthPrompt::Registration);
    window.theme_is("[forms]\nfields = \"underlined\"\ntext_size = 16");
    let place = |window: &Window, text| window.place(text).unwrap();
    // The first one has the focus
    let (first, last) = (place(&window, "First name"), place(&window, "Last name"));
    assert!(first.height() < last.height());
    window.clicks("Last name");
    assert!(place(&window, "First name").height() > first.height());
    assert!(place(&window, "Last name").height() < last.height());
    window.types("Lee");
    assert_eq!(window.state.session.auth.secondary, "Lee");
    let (above, typed) = (place(&window, "Last name"), place(&window, "Lee"));
    assert!(above.y1 < typed.center().y);
}

#[test]
fn a_code_is_as_large_as_the_theme_wants() {
    let mut window = Window::signing_in(code());
    assert!(window.as_wide_as(240.0).is_some());
    window.theme_is("[qr]\nsize = 180\nmargin = 12\nmark = true");
    let plate = window.state.settings.theme.qr.plate(41);
    assert_eq!((plate.picture, plate.mark.is_some()), (164.0, true));
    assert!(window.as_wide_as(188.0).is_some());
}

#[test]
fn a_code_is_sharp_on_a_dense_screen() {
    let mut window = Window::signing_in_at(2.0, code());
    let place = window.as_wide_as(220.0).unwrap();
    let row = window.row(place);
    assert_eq!(row.len(), 440);
    // Between a dark and a light module there is one pixel that has some of both at most
    let gray = |pixel: &u8| (0x40..0xe0).contains(pixel);
    assert!(row.contains(&0xff) && row.iter().any(|pixel| *pixel < 0x40));
    assert!(!row.windows(2).any(|two| two.iter().all(gray)), "{row:?}");
}

/// The window that asks `prompt` with Telegram Desktop's look.
fn like_theirs(prompt: AuthPrompt) -> Window {
    let mut window = Window::signing_in(prompt);
    window.theme_is("base = \"tdesktop\"");
    window
}

#[test]
fn on_a_page_the_main_button_is_always_as_far_down() {
    // A step begins 197 under the top of the window, and 26 more under the cover
    for (prompt, button, top) in [
        (AuthPrompt::Login, "Start Messaging", 223.0),
        (AuthPrompt::EmailAddress, "Next", 197.0),
        (AuthPrompt::Password, "Submit", 197.0),
        (AuthPrompt::Registration, "Sign Up", 197.0),
    ] {
        let window = like_theirs(prompt);
        let place = window.place(button).unwrap().center();
        let middle = Point::new(640.0, top + 266.0 + 21.0);
        assert!((place - middle).hypot() < 1.0, "{button}: {place}");
    }
}

#[test]
fn a_page_says_everything_in_the_window() {
    for prompt in [AuthPrompt::Login, code(), AuthPrompt::Code] {
        let window = like_theirs(prompt);
        for (text, place) in window.texts() {
            assert!(place.x0 >= 0.0 && place.x1 <= 1280.0, "{text}: {place}");
            assert!(place.y0 >= 0.0 && place.y1 <= 800.0, "{text}: {place}");
        }
    }
}

#[test]
fn a_press_beside_the_countries_closes_them() {
    let mut window = like_theirs(AuthPrompt::Login);
    window.act(Action::AuthUsePhone);
    assert!(window.place("Select Country").is_none());
    window.clicks("USA");
    assert!(window.place("Select Country").is_some());
    window.types("andor");
    assert!(window.place("Andorra").is_some());
    window.clicks_at(Point::new(100.0, 700.0));
    assert!(window.place("Select Country").is_none());
    assert!(!window.state.session.auth.country_picker_open);
}

#[test]
fn a_country_has_its_code_in_a_field_of_its_own() {
    let mut window = like_theirs(AuthPrompt::Login);
    window.act(Action::AuthUsePhone);
    window.clicks("USA");
    window.types("andor");
    window.clicks("Andorra");
    window.types("312345");
    let auth = &window.state.session.auth;
    assert_eq!((&*auth.calling_code, &*auth.input), ("+376", "31 23 45"));
    // Where the first field begins is the country's, too
    let (code, number) = (window.place("+376"), window.place("31 23 45"));
    assert!(code.unwrap().x1 <= number.unwrap().x0);
}

#[test]
fn settings_can_be_opened_before_signing_in() {
    let mut window = like_theirs(code());
    window.clicks("SETTINGS");
    assert!(window.place("Connection type").is_some());
    // All around the box the window is darker
    window.clicks_at(Point::new(100.0, 700.0));
    assert!(window.place("Connection type").is_none());
}

#[test]
fn only_who_points_at_the_corner_reads_that_it_connects() {
    let mut window = like_theirs(AuthPrompt::Connecting);
    let needed = BackendEvent::SignInNeeded(LoginDetails::default());
    window.act(Action::Backend(needed));
    let connecting = BackendEvent::ConnectionState(ConnectionState::Connecting);
    window.act(Action::Backend(connecting));
    let words = window.state.session.connection_banner().unwrap();
    assert!(window.place("Start Messaging").is_some());
    assert!(window.place(words).is_none());
    window.points_at(Point::new(22.0, 778.0));
    assert!(window.place(words).is_some());
    window.points_at(Point::new(600.0, 600.0));
    assert!(window.place(words).is_none());
}

/// A theme in which the pages of signing in slide.
const SLIDES: &str = "[sign_in]\nlayout = 'page'\ncover = true\n[motion]\npages = 'slide'";

#[test]
fn a_theme_slides_from_page_to_page() {
    let mut window = Window::signing_in(AuthPrompt::Login);
    window.theme_is(SLIDES);
    let at = |window: &Window, text| window.place(text).map(|place| place.origin());
    let start = at(&window, "tgrs").unwrap();
    window.act(Action::Backend(BackendEvent::AuthPrompt(code())));
    let title = "Scan From Mobile Telegram";
    window.waits(60);
    let coming = at(&window, title).unwrap();
    let going = at(&window, "tgrs").unwrap();
    assert!(
        going.x == start.x && going.y > start.y,
        "{going:?} {start:?}"
    );
    window.waits(300);
    assert_eq!(at(&window, "tgrs"), None);
    let there = at(&window, title).unwrap();
    assert!(
        coming.x == there.x && coming.y > there.y,
        "{coming:?} {there:?}"
    );

    // To a side the other goes at once
    window.act(Action::AuthUsePhone);
    window.waits(60);
    assert_eq!(at(&window, title), None);
    let number = "Your Phone Number";
    let coming = at(&window, number).unwrap();
    window.waits(300);
    let there = at(&window, number).unwrap();
    assert!(
        coming.x > there.x && coming.y == there.y,
        "{coming:?} {there:?}"
    );
    window.act(Action::AuthBack);
    window.waits(60);
    assert_eq!(at(&window, number), None);
}

/// Regression: there were only the clouds.
#[test]
fn icons_are_over_the_clouds_of_the_cover() {
    let mut window = Window::signing_in(AuthPrompt::Login);
    window.theme_is(SLIDES);
    // At each side are four of them, and a cloud of at most five circles
    let sides = window.shapes().into_iter().filter(|&shapes| shapes >= 8);
    assert_eq!(sides.count(), 2, "{:?}", window.shapes());
}

#[test]
fn pages_change_at_once_when_the_desktop_asks_for_less_motion() {
    let mut window = Window::signing_in(AuthPrompt::Login);
    window.theme_is(SLIDES);
    window.hears(XEvent::LessMotion(true));
    window.act(Action::Backend(BackendEvent::AuthPrompt(code())));
    assert!(window.place("tgrs").is_none());
}
