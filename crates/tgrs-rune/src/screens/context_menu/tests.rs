use tgrs_app::bridge::BackendCommand;
use tgrs_core::model::{Media, MediaKind, MessageEntry, TdMessageSender};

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
    assert_eq!(app.rect("Mute notifications")[0], x + 54.0);
}

/// The numbers are those of `reactStrip…` and `AdjustMenuGeometryForSelector`.
#[test]
fn the_reactions_are_in_a_strip_over_the_menu_of_a_message() {
    let sender = TdMessageSender::User(101);
    let message = MessageEntry::plain(90, sender, "Hello", 1_797_314_300);
    let mut app = DemoApp::showing("base = 'tdesktop'", vec![message.clone()]);
    let at = |app: &DemoApp| {
        let [x, y, _, height] = app.rect_of("message90");
        (x + 40.0, y + height / 2.0)
    };
    app.right_click_at(at(&app));
    let menu = app.rect_of("menu");
    let strip = app.rect_of("reactions");
    // Seven of them and the arrow, with reactStripSkip at the sides
    assert_eq!((strip[2], strip[3]), (8.0 * 32.0 + 14.0, 40.0));
    // reactStripExtend
    assert_eq!(strip[1], menu[1] - 49.0);
    assert_eq!(strip[0] + strip[2], menu[0] + menu[2] + 39.0);
    assert!(menu[2] >= strip[2] - 60.0 && strip[0] >= menu[0] - 21.0);
    assert_eq!(app.rect_of("👎")[0], strip[0] + 7.0 + 32.0);
    app.sent();
    let [x, y, width, height] = app.rect_of("👎");
    app.click_at((x + width / 2.0, y + height / 2.0));
    let asked = app.sent();
    let reacts = |command: &BackendCommand| matches!(command, BackendCommand::SetReaction { emoji, add: true, .. } if emoji == "👎");
    assert!(asked.iter().any(reacts), "{asked:?}");
    // They are in the menu otherwise
    let theme = "base = 'tdesktop'\nmenus.reactions = 'inside'";
    let mut app = DemoApp::showing(theme, vec![message]);
    app.right_click_at(at(&app));
    let [_, top, _, height] = app.rect_of("menu");
    let [_, y, ..] = app.rect_of("🎉");
    assert!((top..top + height).contains(&y));
}

/// Regression: a menu too high for the room under the pointer and that over it went on under
/// the window, and "Delete" with it.
#[test]
fn a_long_menu_stays_in_the_window() {
    let file = Media {
        kind: MediaKind::Document,
        file_name: "report.pdf".to_owned(),
        ..Media::default()
    };
    let sender = TdMessageSender::User(101);
    let messages = (90..100)
        .map(|id| MessageEntry::with_media(id, sender, file.clone(), 1_797_314_300 + id as i32));
    let long = "'reply', 'pin', 'forward', 'select', 'copy_link', 'report', 'save_media'";
    let long =
        format!("base = 'tdesktop'\nmenus.fitting = false\nmenus.message = [{long}, {long}]");
    for theme in ["", &long] {
        let mut app = DemoApp::showing(theme, messages.clone().collect());
        let elements = app.runtime.elements().into_iter();
        let rows = elements.filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("message")));
        let near = |rect: &[f32; 4]| (rect[1] + rect[3] / 2.0 - 400.0).abs();
        let row = rows
            .map(|row| row.rect)
            .min_by(|a, b| near(a).total_cmp(&near(b)));
        let [x, y, _, height] = row.unwrap();
        app.right_click_at((x + 30.0, y + height / 2.0));
        let [_, y, _, height] = app.rect_of("menu");
        assert!(height > 420.0, "{theme}: it fits, {height}");
        assert!(
            y >= 8.0 && y + height <= 800.0 - 8.0,
            "{theme}: {y} {height}"
        );
        // With room under the pointer it is there, and over it otherwise
        app.press("Escape");
        app.right_click_at((x + 30.0, 70.0));
        assert_eq!(app.rect_of("menu")[1], 72.0, "{theme}");
        app.press("Escape");
        app.right_click_at((x + 30.0, 740.0));
        let [_, y, _, height] = app.rect_of("menu");
        assert_eq!(y + height, 738.0, "{theme}");
    }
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

#[test]
fn a_line_parts_the_entries_of_a_menu() {
    let list = "menus.open_chat = ['mute', 'line', 'report']";
    // As thick as `expandedMenuSeparator`, or the line under the reactions
    for (theme, line) in [("base = 'tdesktop'\n", 6.0), ("", 1.0)] {
        let mut app = DemoApp::new();
        app.theme_is(&format!("{theme}{list}"));
        app.click("Linebender & GPUI");
        app.click("more");
        let [_, top, _, height] = app.rect_of("entry 0");
        let [_, under, ..] = app.rect_of("entry 1");
        assert_eq!(under - top - height, line + 8.0, "{theme}");
        app.hides("View profile");
    }
}
