use super::*;
use crate::{app::test_support::DemoApp, settings::Settings};
use tgrs_app::session::Action as SessionAction;

/// The demo with the look of a `theme.toml` with `toml` in it.
fn themed(toml: &str) -> DemoApp {
    DemoApp::with_settings(&Settings::with_theme(toml))
}

/// The first and the last row.
fn edges(app: &mut DemoApp) -> (String, String) {
    // An unused key, for the message of the demo to go
    app.press("f5");
    let screen = app.screen();
    let mut rows = screen.lines().map(str::to_owned);
    let first = rows.next().unwrap();
    (first, rows.next_back().unwrap())
}

#[test]
fn the_bars_are_at_the_top_and_the_bottom() {
    let (first, last) = edges(&mut DemoApp::new());
    assert!(first.contains("tgrs - v"), "{first}");
    assert!(last.contains("q quit"), "{last}");
}

#[test]
fn the_bars_go_where_the_theme_has_them() {
    let mut app = themed("[ui.title_bar]\nside = 'bottom'\n[panels.status]\nside = 'top'");
    let (first, last) = edges(&mut app);
    assert!(first.contains("q quit"), "{first}");
    assert!(last.contains("tgrs - v"), "{last}");

    // The status bar is at the edge
    let (first, _) = edges(&mut themed("[panels.status]\nside = 'top'"));
    assert!(first.contains("q quit"), "{first}");
}

#[test]
fn a_hidden_status_bar_still_says_what_went_wrong() {
    let mut app = themed("[ui.title_bar]\nvisible = false\n[panels.status]\nvisible = false");
    app.hides("tgrs - v");
    app.hides("q quit");
    app.send(Action::StatusMessage("Copied".into()));
    app.hides("Copied");
    app.send(Action::ErrorMessage("No network".into()));
    app.shows(&["No network"]);
    app.press("f5");
    app.hides("No network");
}

#[test]
fn the_panes_go_where_the_theme_has_them() {
    let mut app = themed(
        "[panels.chats]\nside = 'right'\n[panels.composer]\nside = 'top'\n\
         [ui.panes]\nchats = 30\ncomposer = 5\norder = ['topics', 'chats']",
    );
    app.open("Linebender");
    let screen = app.screen();
    let row = screen.lines().nth(1).unwrap();
    let column = |text: &str| {
        row.find(text)
            .unwrap_or_else(|| panic!("{text}:\n{screen}"))
    };
    assert!(column("Chats") < column("Topics"), "{screen}");
    let bottom = screen.lines().position(|row| row.starts_with('╰')).unwrap();
    assert_eq!(bottom, 5, "the composer is first, 5 rows high:\n{screen}");

    // Left and right go through them as they are on the screen
    app.send(Action::FocusComponent(ComponentName::Prompt));
    app.send(Action::FocusNextPane);
    assert_eq!(app.focused(), Some(ComponentName::ChatList));
    app.send(Action::FocusNextPane);
    assert_eq!(app.focused(), Some(ComponentName::TopicList));
}

#[test]
fn a_hidden_pane_is_there_once_it_is_asked_for() {
    let mut app = themed("[panels.chats]\nvisible = false\n[panels.composer]\nvisible = false");
    app.hides("Chats");
    assert_eq!(app.focused(), Some(ComponentName::Chat));
    app.open("Alice");
    let empty = app.screen();
    app.send(Action::FocusComponent(ComponentName::Prompt));
    assert_ne!(
        app.screen(),
        empty,
        "the composer shows while it is written in"
    );
    app.act(SessionAction::CancelReplyEdit);
    app.press("esc");
    assert_eq!(app.screen(), empty);
    app.send(Action::FocusComponent(ComponentName::ChatList));
    app.shows(&["Chats"]);
}

/// The screen without the status bar.
fn panes(app: &mut DemoApp) -> Vec<String> {
    let mut rows: Vec<_> = app.screen().lines().map(str::to_owned).collect();
    rows.pop();
    rows
}

#[test]
fn a_saved_theme_is_applied() {
    let mut app = DemoApp::new();
    let before = panes(&mut app);
    app.save_theme(
        "[ui.border]\ndefault = 'double'\n[ui.panes]\nchats = 40\n\
         [ui.title_bar]\nleft = ['folder']",
    );
    app.shows(&["Theme applied", "╔ Chats", " All\n"]);
    app.hides("tgrs - v");
    let row = panes(&mut app).swap_remove(1);
    assert_eq!(row.chars().position(|c| c == '╗'), Some(43), "{row}");

    // One that is no TOML changes nothing, and says so
    let applied = app.context.look();
    app.save_theme("[ui.panes\nchats = 10");
    app.shows(&["theme.toml", "╔ Chats"]);
    assert_eq!(app.context.look(), applied);

    app.save_theme("");
    assert_eq!(panes(&mut app), before);
}

#[test]
fn what_was_resized_stays_so_unless_the_theme_changes_the_panes() {
    let mut app = DemoApp::new();
    let before = panes(&mut app);
    app.press("alt+right alt+right");
    let resized = panes(&mut app);
    assert_ne!(resized, before);
    app.save_theme("[highlight.Normal]\nbold = true");
    assert_eq!(panes(&mut app), resized);

    app.save_theme("[panels.chats]\nvisible = false");
    app.hides("Chats");
    assert_eq!(app.focused(), Some(ComponentName::Chat));
}

#[test]
fn what_is_wrong_in_a_saved_theme_is_told() {
    let mut app = DemoApp::new();
    app.save_theme("[ui.panes]\nchats = 5\n[highlight.Normal]\nbold = true");
    app.shows(&["[ui.panes] chats"]);
}
