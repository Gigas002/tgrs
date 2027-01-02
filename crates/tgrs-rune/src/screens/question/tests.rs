use tgrs_app::bridge::BackendCommand;

use crate::app::test_support::DemoApp;

/// What is asked before this message of Alice's is deleted.
const ASKED: &str = "Do you want to delete this message?";

/// Asks in a box whether a message is to be deleted.
fn asks() -> DemoApp {
    let mut app = DemoApp::new();
    app.theme_is("base = \"tdesktop\"");
    app.sent();
    app.right_click("render cleanly");
    app.click("Delete");
    app.shows(&[ASKED, "Also delete for Alice", "Cancel"]);
    assert!(app.sent().is_empty());
    app
}

/// Whether the message was deleted for the other person too; `None` if it wasn't deleted.
fn deleted(app: &mut DemoApp) -> Option<bool> {
    let sent = app.sent();
    sent.iter().find_map(|command| match command {
        BackendCommand::DeleteMessages { revoke, .. } => Some(*revoke),
        _ => None,
    })
}

#[test]
fn the_box_is_as_wide_as_telegrams_and_in_the_middle() {
    let app = asks();
    let [x, y, w, h] = app.rect_of("question");
    assert_eq!((w, x, y + h / 2.0), (320.0, 390.0, 400.0));
    // The text, what to check 20 under it, and the buttons
    assert_eq!(h, 22.0 + 22.0 + 20.0 + 22.0 + 8.0 + 54.0);
}

#[test]
fn a_yes_deletes_for_both_unless_unchecked() {
    let mut app = asks();
    app.click("Delete");
    app.hides(ASKED);
    assert_eq!(deleted(&mut app), Some(true));
    let mut app = asks();
    app.click("Also delete for Alice");
    app.press("Enter");
    app.hides(ASKED);
    assert_eq!(deleted(&mut app), Some(false));
}

#[test]
fn a_menu_walked_by_keys_only_asks() {
    let mut app = DemoApp::new();
    app.theme_is("base = \"tdesktop\"\n[menus]\nmessage = [\"delete\", \"reply\"]");
    app.sent();
    app.right_click("render cleanly");
    app.press("Down Enter");
    app.shows(&[ASKED]);
    assert_eq!(deleted(&mut app), None);
    app.press("Enter");
    app.hides(ASKED);
    assert_eq!(deleted(&mut app), Some(true));
}

#[test]
fn a_no_deletes_nothing() {
    let mut app = asks();
    app.click("Cancel");
    app.hides(ASKED);
    let mut other = asks();
    other.press("Escape");
    other.hides(ASKED);
    let mut outside = asks();
    outside.click_at((40.0, 700.0));
    outside.hides(ASKED);
    for app in [&mut app, &mut other, &mut outside] {
        assert_eq!(deleted(app), None);
    }
}

#[test]
fn shortcuts_wait_for_the_answer() {
    let mut app = asks();
    app.press("Ctrl+f");
    app.press("Escape");
    app.hides(ASKED);
    app.hides("Search messages");
}

#[test]
fn what_is_behind_the_box_stays_open() {
    let mut app = DemoApp::new();
    app.theme_is("base = \"tdesktop\"");
    app.click_at((27.0, 27.0));
    app.settle();
    app.click("Settings");
    app.settle();
    app.click("Log out");
    app.shows(&["Are you sure you want to log out?"]);
    app.press("Escape");
    app.hides("Are you sure you want to log out?");
    app.shows(&["Log out"]);
}
