use tgrs_app::{
    bridge::AuthPrompt,
    session::{Action, Open},
};

use xilem::masonry::kurbo::Point;

use crate::test_support::Window;

#[test]
fn every_button_has_its_icon() {
    let mut window = Window::signing_in(AuthPrompt::Ready);
    assert!(window.has_its_icons());
    window.act(Action::Open(Open::MainMenu));
    assert!(window.has_its_icons());

    let mut window = Window::signing_in(AuthPrompt::Login);
    window.theme_is("[sign_in]\ncover = true");
    assert!(window.has_its_icons());
}

#[test]
fn an_icon_has_another_color_under_the_pointer() {
    let mut window = Window::with_chats();
    window.theme_is("[colors]\n\"iconButton.hoverIcon\" = \"#ff0000\"");
    let away = Point::new(640.0, 400.0);
    window.points_at(away);
    let usual = window.picture();
    window.points_at(Point::new(34.0, 27.0));
    let red = |picture: &[u8]| {
        let (pixels, _) = picture.as_chunks::<4>();
        let mut pixels = pixels.iter();
        pixels.any(|[r, g, b, _]| *r > 0x90 && *g < 0x30 && *b < 0x30)
    };
    assert!(!red(&usual));
    assert!(red(&window.picture()));
    window.points_at(away);
    assert_eq!(window.picture(), usual);
    // A press on it does what the button does
    window.clicks_at(Point::new(34.0, 27.0));
    assert!(window.place("Settings").is_some());
}
