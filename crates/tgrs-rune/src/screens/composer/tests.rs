use crate::app::test_support::DemoApp;

/// What she wrote.
const HERS: &str = "Testing the new GPUI";

/// Alice's chat with this theme while a reply to her is written.
fn replying(theme: &str) -> DemoApp {
    let mut app = DemoApp::in_chat("Alice");
    app.theme_is(theme);
    app.right_click(HERS);
    app.click("Reply");
    app.settle();
    app
}

/// The numbers are those of Telegram Desktop's `.style` files.
#[test]
fn a_theme_measures_the_line_of_a_reply() {
    let mut app = replying("base = 'tdesktop'");
    let [left, top, width, height] = app.rect_of("banner");
    // historyReplyHeight, over historySendSize
    assert_eq!([top, height], [800.0 - 46.0 - 49.0, 49.0]);
    // historyReplySkip, and lines of 18 from msgReplyPadding on
    let [title, says] = ["Reply to Alice", HERS].map(|text| app.rect(text));
    assert_eq!([title[0], says[0]], [left + 53.0; 2]);
    assert_eq!([title[1], says[1]], [top + 6.875, top + 24.875]);
    // historyReplyCancel
    let cancel = app.rect_of("banner-close");
    assert_eq!(
        [cancel[0], cancel[2], cancel[3]],
        [left + width - 49.0, 49.0, 49.0]
    );
    app.click_at((cancel[0] + 24.0, cancel[1] + 24.0));
    app.settle();
    app.hides("Reply to Alice");
}

#[test]
fn the_line_of_a_reply_is_as_high_as_its_text_without_a_theme() {
    let app = replying("");
    let [left, _, _, height] = app.rect_of("banner");
    assert_eq!(app.rect("Reply to Alice")[0], left + 14.0);
    assert!(height < 49.0, "{height}");
}
