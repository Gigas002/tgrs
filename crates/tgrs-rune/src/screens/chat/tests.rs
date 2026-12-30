use crate::app::test_support::DemoApp;

/// The app with this theme, and the first chat open.
fn themed(file: &str) -> DemoApp {
    let mut app = DemoApp::new();
    app.theme_is(file);
    app
}

/// The numbers are those of Telegram Desktop's `chat.style`.
#[test]
fn a_theme_measures_the_messages() {
    let app = themed("base = 'tdesktop'");
    let edge = app.rect_of("header")[0];
    // msgMargin and msgPadding, and two lines of normalFont
    let [x, y, _, height] = app.rect("Notice how short");
    assert_eq!((x, height), (edge + 16.0 + 11.0, 2.0 * 18.0));
    assert_eq!(y, app.rect_of("message4")[1] + 6.0 + 8.0);
    // In the same group there is no margin over a message, and historyPaddingBottom under all
    let last = app.rect_of("message5");
    assert_eq!(app.rect("render cleanly")[1], last[1] + 8.0);
    assert_eq!(app.rect_of("composer")[1], last[1] + last[3] + 8.0);
    // msgServiceMargin and msgServicePadding around a line of semiboldFont
    let [_, first, _, height] = app.rect_of("message1");
    let day = app.rect_of("message2")[1] - first - height;
    assert_eq!(day, 10.0 + 3.0 + 18.0 + 4.0 + 2.0);
}
