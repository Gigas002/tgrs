use tgrs_app::{
    bridge::{AuthAnswer, AuthPrompt, BackendCommand},
    session::Action,
};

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

#[test]
fn everything_said_on_the_card_is_inside_of_it() {
    let link = "tg://login?token=AQIDBAUGBwgJCgsMDQ4PEBESExQVFhcYGRobHB0eHyA".to_owned();
    for prompt in [
        AuthPrompt::Login,
        AuthPrompt::QrCode { link },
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
