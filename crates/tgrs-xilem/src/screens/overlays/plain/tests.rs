use tgrs_app::session::{Action, Open, overlay::SettingsPage};
use xilem::masonry::kurbo::Point;

use crate::test_support::Window;

const PLAIN: &str = r#"
[menus]
main = "drawer"

[sizes]
"drawer.width" = 400
"drawer.height" = 0
"drawer.top" = 30

[panels.info]
mode = "modal"
rows = "plain"
"#;

fn opened() -> Window {
    let mut window = Window::with_chats();
    window.theme_is(PLAIN);
    window.act(Action::Open(Open::Settings(SettingsPage::Root)));
    window
}

#[test]
fn a_line_of_settings_says_one_thing() {
    let mut window = opened();
    let vm = window.state.session.drawer_vm().unwrap();
    let explained = vm.rows.iter().find(|row| row.explained).unwrap();
    assert!(window.place(&explained.title).is_some());
    assert!(window.place(&explained.subtitle).is_none());
    window.theme_is("");
    assert!(window.place(&explained.subtitle).is_some());
}

#[cfg(feature = "extended-profile")]
#[test]
fn the_parts_of_settings_are_where_telegram_has_them() {
    let window = opened();
    let place = |text: &str| window.place(text).unwrap();
    let left = (1280.0 - 400.0) / 2.0;
    // The user is the first thing under the title
    assert_eq!(place("Settings").x0, left + 24.0);
    assert_eq!(place("Ferris").x0, left + 112.0);
    let (first, second) = (place("Edit profile"), place("Birthday, channel & accent"));
    assert_eq!(first.x0, left + 60.0);
    assert_eq!(second.y0 - first.y0, 40.0);
    // A line without an icon
    let switch = place("Send with Ctrl+Enter");
    assert_eq!(switch.x0, left + 22.0);
    let mut line = window.buttons().into_iter();
    let line = line.rfind(|line| line.contains(switch.center())).unwrap();
    assert_eq!((line.x0, line.width(), line.height()), (left, 400.0, 38.0));
}

#[test]
fn a_switch_shows_what_is_on() {
    let mut window = opened();
    let is_on = |window: &Window| {
        let vm = window.state.session.drawer_vm().unwrap();
        vm.rows.iter().find_map(|row| row.on).unwrap()
    };
    let place = window.place("Send with Ctrl+Enter").unwrap();
    let right = Point::new(840.0, place.center().y);
    let shown = |window: &mut Window| {
        // The pointer lights a line up
        window.points_at(Point::new(5.0, 5.0));
        window.row(place.with_origin((right.x - 60.0, place.y0)))
    };
    assert!(!is_on(&window));
    let off = shown(&mut window);
    window.clicks_at(right - (10.0, 0.0));
    assert!(is_on(&window));
    assert_ne!(shown(&mut window), off);
    window.clicks("Send with Ctrl+Enter");
    assert!(!is_on(&window));
    assert_eq!(shown(&mut window), off);
}

#[test]
fn a_page_of_settings_has_a_way_back() {
    let mut window = opened();
    window.clicks("Edit profile");
    assert!(window.place("Log out").is_none());
    // The title is after the arrow
    assert_eq!(window.place("Edit profile").unwrap().x0, 440.0 + 60.0);
    window.clicks_at(Point::new(440.0 + 6.0 + 20.0, 30.0 + 28.0));
    assert!(window.place("Log out").is_some());
    window.clicks_at(Point::new(840.0 - 8.0 - 20.0, 30.0 + 28.0));
    assert!(window.state.session.drawer_vm().is_none());
}
