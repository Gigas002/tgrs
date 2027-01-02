use xilem::masonry::{core::CursorIcon, kurbo::Point};

use crate::{
    state::{KeyPress, WindowLook, XEvent},
    test_support::Window,
};

/// The desktop has made the window like this.
fn is(window: &mut Window, look: WindowLook) {
    window.hears(XEvent::Shortcut(KeyPress::Window(look)));
}

/// The window in a desktop that lets tgrs draw the frame, if the theme wants that.
fn free() -> Window {
    let mut window = Window::with_chats();
    is(&mut window, WindowLook::default());
    window
}

/// The window with a frame by tgrs.
fn framed() -> Window {
    let mut window = free();
    window.theme_is("base = 'tdesktop'");
    window
}

#[test]
fn the_window_has_a_bar_over_everything_if_the_frame_is_tgrs_s() {
    let mut window = free();
    assert_eq!(window.place("Minimize"), None, "the desktop has its own");
    let (top, high) = (window.place("Alice").unwrap().y0, window.state.size.height);

    window.theme_is("[window]\nframe = 'own'");
    let place = |window: &Window, button| window.place(button).unwrap();
    assert_eq!(window.place("Alice").unwrap().y0, top + 24.0);
    assert_eq!(window.state.size.height, high - 24.0);
    // From the right edge inwards
    let (minimize, maximize) = (place(&window, "Minimize"), place(&window, "Maximize"));
    let close = place(&window, "Close");
    assert_eq!(
        [minimize.x1, maximize.x1, close.x1],
        [1208.0, 1244.0, 1280.0]
    );
    for button in [minimize, maximize, close] {
        assert_eq!((button.y0, button.y1), (0.0, 24.0));
    }

    window.theme_is("");
    assert_eq!(window.place("Minimize"), None);
    assert_eq!(window.place("Alice").unwrap().y0, top);
}

#[test]
fn the_bar_closes_the_window_whatever_is_open() {
    let mut window = framed();
    window.asks_for_menu_of("Alice");
    assert!(window.state.session.menu.is_some());
    window.clicks("Close");
    assert!(!window.state.running);
}

#[test]
fn the_bar_follows_the_window() {
    let mut window = framed();
    let usual = WindowLook::default();
    let bar = window.place("Minimize").unwrap();
    let active = window.row(bar);
    is(
        &mut window,
        WindowLook {
            active: false,
            ..usual
        },
    );
    assert_ne!(window.row(bar), active, "another window is used");

    is(
        &mut window,
        WindowLook {
            maximized: true,
            ..usual
        },
    );
    assert!(window.place("Restore").is_some());
    assert_eq!(window.place("Maximize"), None);
}

#[test]
fn there_is_no_bar_where_the_desktop_draws_one_or_over_the_whole_screen() {
    let mut window = framed();
    let usual = WindowLook::default();
    for look in [
        WindowLook {
            decorated: true,
            ..usual
        },
        WindowLook {
            full_screen: true,
            ..usual
        },
    ] {
        is(&mut window, look);
        assert_eq!(window.place("Minimize"), None, "{look:?}");
        is(&mut window, usual);
        assert!(window.place("Minimize").is_some());
    }
}

#[test]
fn a_window_without_a_frame_by_the_desktop_is_sized_by_its_edges() {
    let mut window = free();
    let at = |window: &mut Window, x, y| {
        window.points_at(Point::new(x, y));
        window.cursor()
    };
    assert_eq!(at(&mut window, 1278.0, 400.0), CursorIcon::Default);

    window.theme_is("[window]\nframe = 'own'");
    assert_eq!(at(&mut window, 1278.0, 400.0), CursorIcon::EwResize);
    assert_eq!(at(&mut window, 640.0, 798.0), CursorIcon::NsResize);
    assert_eq!(at(&mut window, 1278.0, 798.0), CursorIcon::NwseResize);
    assert_eq!(at(&mut window, 640.0, 12.0), CursorIcon::Default, "the bar");

    let maximized = WindowLook {
        maximized: true,
        ..WindowLook::default()
    };
    is(&mut window, maximized);
    assert_eq!(at(&mut window, 1278.0, 400.0), CursorIcon::Default);
}

#[test]
fn the_corners_are_round_if_the_window_was_opened_for_that() {
    let mut window = framed();
    // How much is seen of the first pixel
    let corner = |window: &mut Window| window.picture()[3];
    assert_eq!(corner(&mut window), 255);

    window.state.rounds = true;
    is(
        &mut window,
        WindowLook {
            active: false,
            ..WindowLook::default()
        },
    );
    assert_eq!(corner(&mut window), 0);

    is(
        &mut window,
        WindowLook {
            maximized: true,
            ..WindowLook::default()
        },
    );
    assert_eq!(corner(&mut window), 255, "it is at the edges of the screen");
}
