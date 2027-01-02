use crate::app::test_support::DemoApp;

/// The numbers are those of Telegram Desktop's `.style` files.
#[test]
fn the_main_menu_comes_from_the_edge_of_the_window() {
    let mut app = DemoApp::new();
    app.theme_is("base = 'tdesktop'");
    app.click_at((27.0, 27.0));
    app.settle();
    // mainMenuWidth, over the whole height of the window
    let [x, y, width, height] = app.rect_of("main-menu");
    assert_eq!([x, y, width], [0.0, 0.0, 274.0]);
    assert!(height > 600.0);
    // mainMenuCoverHeight and mainMenuSkip; then mainMenuButton, and a line between two skips
    assert_eq!(app.rect_of("main menu 0"), [0.0, 140.0, 274.0, 40.0]);
    assert_eq!(app.rect_of("main menu 1"), [0.0, 193.0, 274.0, 40.0]);
    assert_eq!(app.rect("My profile")[0], 61.0);
    app.shows(&["Ferris", "Settings", "tgrs", "Version"]);
    app.hides("How others see you");
    app.click_at((700.0, 400.0));
    app.hides("My profile");
}
