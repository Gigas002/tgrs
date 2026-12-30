#[cfg(feature = "timed-ttl")]
use tgrs_app::bridge::BackendCommand;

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

#[cfg(feature = "timed-ttl")]
#[test]
fn an_entry_opens_a_menu_beside_itself() {
    let mut app = DemoApp::new();
    app.theme_is("[menus]\nmute = 'together'");
    app.right_click("Linebender & GPUI");
    app.hides("Mute forever");
    app.click("Mute notifications");
    app.shows(&["Mute for 1 hour", "Mute forever", "View profile"]);
    let [x, _, width, _] = app.rect_of("menu");
    assert!(app.rect_of("submenu")[0] >= x + width - 6.0);
    // The pointer elsewhere closes it, and back again opens it
    app.point_at(app.place("View profile"));
    app.hides("Mute forever");
    app.point_at(app.place("Mute notifications"));
    app.click("Mute for 8 hours");
    app.hides("View profile");
    let mute = |command: &BackendCommand| matches!(command, BackendCommand::MuteChatFor { .. });
    assert!(app.sent().iter().any(mute));
}

#[cfg(feature = "timed-ttl")]
#[test]
fn a_menu_is_as_wide_as_the_arrow_of_an_entry_needs() {
    let mut app = DemoApp::new();
    app.theme_is("base = 'tdesktop'");
    app.right_click("You: Shared");
    let [x, _, width, _] = app.rect_of("menu");
    let [words, _, long, _] = app.rect("Mute notifications");
    // At the right of a text, and the 24 of the arrow with itemRightSkip after them
    assert_eq!(x + width, words + long + 15.0 + 24.0 + 6.0);
}
