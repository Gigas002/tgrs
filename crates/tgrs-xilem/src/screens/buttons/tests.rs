use tgrs_app::{
    bridge::AuthPrompt,
    session::{Action, Open},
};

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
