use tgrs_app::{
    bridge::{AuthAnswer, AuthPrompt, BackendCommand},
    session::Action,
};

use xilem::masonry::kurbo::Point;

use crate::test_support::Window;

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
        assert!(texts.iter().any(|(_, place)| inner.y1 - place.y1 < 1.0));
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
