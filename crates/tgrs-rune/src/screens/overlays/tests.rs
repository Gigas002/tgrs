use crate::app::test_support::DemoApp;

fn in_settings(theme: &str) -> DemoApp {
    let mut app = DemoApp::new();
    app.theme_is(theme);
    app.click_at((27.0, 27.0));
    app.settle();
    app.click("Settings");
    app.settle();
    app
}

/// The numbers are those of Telegram Desktop's `.style` files.
#[test]
fn a_theme_gives_each_setting_one_line() {
    let mut app = in_settings("base = 'tdesktop'");
    let [left, top, width, _] = app.rect_of("modal-card");
    // infoDesiredWidth, at a 24th of the window's height
    assert_eq!([top, width], [33.0, 392.0]);
    // infoLayerTopBarHeight; settingsPhotoTop, settingsPhotoBottom and the picture between
    let cover = top + 56.0;
    assert_eq!(app.rect_of("settings-cover"), [left, cover, 392.0, 96.0]);
    // boxDividerHeight and defaultVerticalListSkip; then settingsButton
    let first = cover + 96.0 + 8.0 + 6.0;
    assert_eq!(app.rect_of("row0"), [left, first, 392.0, 40.0]);
    assert_eq!(app.rect("Edit profile")[0], left + 60.0);
    // settingsButtonNoIcon
    assert_eq!(app.rect("Send with Ctrl+Enter")[0], left + 22.0);
    app.shows(&["Ferris", "Log out"]);
    app.hides("Configure desktop alerts");
    app.click("Notifications");
    app.settle();
    app.shows(&["Private chats · Message preview"]);
    app.hides("On");
}

#[test]
fn a_page_of_settings_goes_back_and_closes_where_its_icons_are() {
    let mut app = in_settings("base = 'tdesktop'");
    app.click("Notifications");
    app.settle();
    click_on(&mut app, "drawer-back");
    app.shows(&["Ferris", "Log out"]);
    click_on(&mut app, "drawer-close");
    app.hides("Log out");
}

#[test]
fn settings_are_explained_without_a_theme() {
    let app = in_settings("");
    app.shows(&["Settings", "Edit profile", "Configure desktop alerts"]);
    let [_, _, width, height] = app.rect_of("modal-card");
    assert_eq!([width, height], [440.0, 520.0]);
}

fn click_on(app: &mut DemoApp, key: &str) {
    let [x, y, w, h] = app.rect_of(key);
    app.click_at((x + w / 2.0, y + h / 2.0));
    app.settle();
}

/// The numbers are those of Telegram Desktop's `.style` files.
#[test]
fn a_theme_shows_a_profile_in_sections() {
    let mut app = DemoApp::in_chat("Linebender & GPUI");
    app.theme_is("base = 'tdesktop'");
    click_on(&mut app, "header right 2");
    let [left, top, width, _] = app.rect_of("profile 102");
    assert_eq!([top, width], [0.0, 340.0]);
    // infoProfileTopBarHeightMax, infoProfileSkip, infoProfileButton, boxDividerHeight
    let links = app.rect_of("section 0");
    assert_eq!(links, [left, 236.0, width, 52.0]);
    assert_eq!(app.rect("1 shared link")[0], left + 79.0);
    assert_eq!(app.rect_of("section 1")[1], 236.0 + 52.0 + 8.0);
    app.shows(&["Mute", "Leave", "Report", "3 MEMBERS", "Ferris"]);
    // A kind of its media is a page of its own
    app.click("1 shared link");
    app.settle();
    app.shows(&["Links"]);
    app.hides("3 MEMBERS");
    click_on(&mut app, "drawer-back");
    app.shows(&["3 MEMBERS"]);
}

#[test]
fn a_profile_is_its_fields_without_a_theme() {
    let mut app = DemoApp::in_chat("Alice");
    click_on(&mut app, "header right 2");
    app.shows(&["Info", "Bio", "ID", "Archive", "Photos"]);
}
