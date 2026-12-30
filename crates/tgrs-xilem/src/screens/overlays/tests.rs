use tgrs_app::{
    bridge::AuthPrompt,
    session::{Action, Open},
};
use xilem::masonry::kurbo::{Point, Rect};

use super::{Height, height};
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

#[test]
fn a_box_is_as_high_as_the_theme_says() {
    assert_eq!(height(520.0, 0.0, 800.0, true), Height::Always(520.0));
    // Settings while signing in are only a few lines
    assert_eq!(height(520.0, 0.0, 800.0, false), Height::AtMost(520.0));
    // Without a height, what is over the box is free under it as well
    assert_eq!(height(0.0, 33.0, 800.0, true), Height::AtMost(734.0));
    assert_eq!(height(0.0, 0.0, 800.0, true), Height::AtMost(760.0));
}

#[test]
fn a_box_is_where_the_theme_says() {
    let mut window = Window::with_chats();
    window.act(Action::Open(Open::MainMenu));
    let usual = window.as_wide_as(440.0).unwrap();
    assert_eq!((usual.y0, usual.height()), (140.0, 520.0));
    window.theme_is("[sizes]\n\"drawer.width\" = 392\n\"drawer.height\" = 0\n\"drawer.top\" = 300");
    let own = window.as_wide_as(392.0).unwrap();
    // What doesn't fit is scrolled
    assert_eq!((own.y0, own.height()), (300.0, 200.0));
}

#[test]
fn what_is_over_a_box_is_beside_it_too() {
    let mut window = Window::with_chats();
    window.theme_is("[sizes]\n\"drawer.top\" = 60");
    window.act(Action::Open(Open::MainMenu));
    window.clicks_at(Point::new(640.0, 30.0));
    assert!(window.as_wide_as(440.0).is_none());
}

#[test]
fn the_bar_of_a_long_list_is_there_while_the_pointer_moves_over_it() {
    let mut window = Window::with_chats();
    window.theme_is("[sizes]\n\"drawer.height\" = 300");
    window.act(Action::Open(Open::MainMenu));
    window.waits(10);
    let inside = window.as_wide_as(440.0).unwrap();
    let edge = Rect::new(inside.x1 - 12.0, 340.0, inside.x1 - 2.0, 342.0);
    let is_plain = |row: Vec<u8>| row.iter().all(|pixel| *pixel == row[0]);
    assert!(is_plain(window.row(edge)));
    window.points_at(inside.center());
    window.waits(100);
    window.waits(100);
    assert!(!is_plain(window.row(edge)));
    // The pointer rests
    window.waits(500);
    window.waits(500);
    assert!(is_plain(window.row(edge)));
}
