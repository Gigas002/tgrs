use tgrs_app::{
    bridge::BackendCommand,
    session::{Action, Open, view_model::main_menu::HOMEPAGE},
};
use xilem::masonry::kurbo::Point;

use super::WIDTH;
use crate::test_support::Window;

fn opened() -> Window {
    let mut window = Window::with_chats();
    window.theme_is("[menus]\nmain = \"drawer\"");
    window.act(Action::Open(Open::MainMenu));
    window
}

fn is_open(window: &Window) -> bool {
    window.state.session.main_menu_vm().is_some()
}

#[cfg(feature = "contacts")]
#[test]
fn the_menu_is_at_the_edge_of_the_window() {
    let window = opened();
    let place = |text: &str| window.place(text).unwrap();
    let menu = window.as_wide_as(WIDTH).unwrap();
    assert_eq!((menu.x0, menu.y0, menu.y1), (0.0, 0.0, 800.0));
    assert_eq!(place("Ferris").x0, 26.0);
    let (contacts, saved) = (place("Contacts"), place("Saved Messages"));
    assert_eq!((contacts.x0, saved.y0 - contacts.y0), (61.0, 40.0));
    // What is under the entries is at the bottom of the window
    let version = window.state.session.main_menu_vm().unwrap().version;
    assert_eq!(place(&version).y1, 800.0 - 17.0);
}

#[test]
fn a_press_beside_the_menu_and_escape_close_it() {
    let mut window = opened();
    // There is nothing at the right of a name
    window.clicks_at(Point::new(WIDTH - 5.0, 40.0));
    assert!(is_open(&window));
    window.clicks_at(Point::new(WIDTH + 5.0, 40.0));
    assert!(!is_open(&window));
    assert!(window.as_wide_as(WIDTH).is_none());
    window.act(Action::Open(Open::MainMenu));
    window.escapes();
    assert!(!is_open(&window));
}

#[test]
fn an_entry_of_the_menu_opens_what_it_says() {
    let mut window = opened();
    window.clicks("Settings");
    assert!(!is_open(&window));
    let vm = window.state.session.drawer_vm().unwrap();
    assert_eq!(vm.title, "Settings");
}

#[test]
fn the_name_of_the_app_leads_to_its_page() {
    let mut window = opened();
    window.has_no_backend();
    window.asked();
    let mut texts = window.texts().into_iter();
    let name = texts.find(|(says, _)| says == "tgrs").unwrap().1;
    window.clicks_at(name.center());
    let asked = window.asked();
    let page = |command: &BackendCommand| matches!(command, BackendCommand::OpenUrl(url) if url == HOMEPAGE);
    assert!(asked.iter().any(page), "{asked:?}");
}
