use crate::app::test_support::DemoApp;

/// The numbers are those of Telegram Desktop's `.style` files.
#[test]
fn a_theme_measures_the_menus() {
    let mut app = DemoApp::new();
    app.theme_is("base = 'tdesktop'");
    app.right_click("You: Shared");
    let [x, y, width, _] = app.rect_of("menu");
    // popupMenuWithIcons: 5 over the first entry; menuWithIcons: 34 high, the text at 54
    let entry = |at: f32| [x, y + 5.0 + 34.0 * at, width, 34.0];
    assert_eq!(app.rect_of("entry 0"), entry(0.0));
    assert_eq!(app.rect_of("entry 3"), entry(3.0));
    assert_eq!(app.rect("View profile")[0], x + 54.0);
}
