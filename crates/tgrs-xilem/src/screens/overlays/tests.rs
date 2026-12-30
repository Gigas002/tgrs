use tgrs_app::{
    bridge::AuthPrompt,
    session::{Action, Open},
};
use xilem::masonry::kurbo::Point;

use crate::test_support::Window;

#[test]
fn a_press_beside_a_box_closes_it() {
    let mut window = Window::signing_in(AuthPrompt::Ready);
    window.theme_is("[panels.info]\nmode = \"modal\"");
    window.act(Action::Open(Open::Privacy));
    let title = window.state.session.drawer_vm().unwrap().title;
    assert!(window.place(&title).is_some());
    window.clicks_at(Point::new(1200.0, 700.0));
    assert!(window.place(&title).is_none());
}
