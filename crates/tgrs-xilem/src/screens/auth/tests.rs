use tgrs_app::bridge::{AuthAnswer, AuthPrompt, BackendCommand};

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
