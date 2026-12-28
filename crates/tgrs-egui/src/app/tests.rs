use egui::{Modifiers, PointerButton, Role};
use egui_kittest::kittest::Queryable;
use tgrs_app::{
    bridge::{AuthPrompt, BackendCommand, BackendEvent},
    session::Input,
    theme::panels::Panel,
};

use super::{test_support::DemoApp, *};

fn sent_texts(app: &mut DemoApp) -> Vec<String> {
    let texts = app.sent().into_iter().filter_map(|command| match command {
        BackendCommand::SendMessage { text, .. } => Some(text),
        _ => None,
    });
    texts.collect()
}

#[test]
fn a_chat_opens_and_a_message_is_sent() {
    let mut app = DemoApp::new();
    app.shows(&["Alice", "Linebender & GPUI", "UI Design Notes"]);
    app.click("UI Design Notes");
    app.shows(&[
        "Night theme palette matches official tdesktop.",
        "3 members",
    ]);
    app.click("Write a message");
    app.type_text("hello");
    app.press("Enter");
    assert_eq!(sent_texts(&mut app), ["hello"]);
    app.shows(&["hello"]);
    assert!(app.harness.state().session.composer.text.is_empty());
}

#[test]
fn shift_enter_starts_a_line_and_ctrl_b_marks_bold() {
    let mut app = DemoApp::in_chat("Alice");
    app.click("Write a message");
    app.type_text("one");
    app.press("shift+Enter");
    app.press("ctrl+B");
    app.type_text("two");
    app.press("Enter");
    assert_eq!(sent_texts(&mut app), ["one\n**two**"]);
}

#[test]
fn a_shortcut_doesnt_write_its_letter() {
    let mut app = DemoApp::in_chat("Alice");
    app.click("Write a message");
    app.type_text("draft");
    app.press("ctrl+F");
    app.shows(&["Search messages"]);
    app.type_text("HOLLOW");
    app.press("Enter");
    let session = &app.harness.state().session;
    assert_eq!(session.overlay.input(), Some("HOLLOW"));
    assert_eq!(session.composer.text, "draft");
    app.press("Escape");
    app.hides("Search messages");
}

#[test]
fn the_menu_of_a_message_replies_and_a_click_beside_it_closes_it() {
    let mut app = DemoApp::in_chat("Alice");
    app.right_click("Notice how short");
    app.shows(&["Copy text", "Delete for everyone"]);
    let beside = egui::pos2(500.0, 100.0);
    app.press_mouse(beside, PointerButton::Primary, Modifiers::NONE);
    app.hides("Copy text");
    app.right_click("Notice how short");
    app.click("Reply");
    app.hides("Copy text");
    assert!(app.harness.state().session.composer_vm().banner.is_some());
}

#[test]
fn the_keyboard_goes_through_the_menu() {
    let mut app = DemoApp::in_chat("Alice");
    app.right_click("Notice how short");
    // Its first entry has the focus
    app.press("Enter");
    app.hides("Copy text");
    assert!(app.harness.state().session.composer_vm().banner.is_some());
    // The composer has it again
    app.type_text("answer");
    app.press("Enter");
    assert_eq!(sent_texts(&mut app), ["answer"]);
}

#[test]
fn dragging_over_messages_selects_them() {
    let mut app = DemoApp::in_chat("Alice");
    let from = app.place("Notice how short");
    let to = app.place("render cleanly too");
    let beside = |pos: Pos2| egui::pos2(1080.0, pos.y);
    app.drag(beside(from), beside(to));
    app.shows(&["Forward (2)", "Delete (2)"]);
    app.click("Cancel");
    app.hides("Forward (2)");
}

#[test]
fn dragging_over_text_selects_it() {
    let mut app = DemoApp::in_chat("Alice");
    let middle = app.place("Hey! Testing");
    app.drag(middle, middle + egui::vec2(400.0, 0.0));
    app.hides("Forward");
    app.press("ctrl+C");
    let copied = app.sent().into_iter().find_map(|command| match command {
        BackendCommand::CopyText(text) => Some(text),
        _ => None,
    });
    let copied = copied.unwrap();
    assert!(
        !copied.is_empty() && "Hey! Testing the new GPUI frontend for tgrs?".ends_with(&copied)
    );
}

#[test]
fn an_emoji_from_the_picker_goes_into_the_message() {
    let mut app = DemoApp::in_chat("Alice");
    app.click("emoji");
    app.click("Emoji");
    app.click("😂");
    assert_eq!(app.harness.state().session.composer.text, "😂");
    app.shows(&["Stickers"]);
    app.click("emoji");
    app.hides("Stickers");
}

#[test]
fn a_forum_shows_its_topics() {
    let mut app = DemoApp::in_chat("Linebender & GPUI");
    app.shows(&["All messages", "GPUI vs Xilem"]);
    app.click("back");
    app.hides("GPUI vs Xilem");
}

#[test]
fn the_profile_opens_beside_the_chat() {
    let mut app = DemoApp::in_chat("UI Design Notes");
    app.click("info");
    app.shows(&["Chat Info", "Videos", "Ferris"]);
    app.click("close");
    app.hides("Chat Info");
}

#[test]
fn a_password_is_hidden_until_asked_for() {
    let mut app = DemoApp::new();
    app.backend_says(BackendEvent::AuthPrompt(AuthPrompt::Password));
    app.harness
        .ctx
        .memory_mut(|m| m.request_focus(input_id(Input::Auth)));
    app.type_text("secret");
    app.hides("secret");
    app.click("eye");
    app.shows(&["secret"]);
}

#[test]
fn a_saved_theme_is_drawn_at_once() {
    let mut app = DemoApp::in_chat("Alice");
    let width = |app: &DemoApp| {
        app.harness
            .state()
            .settings
            .theme
            .panels
            .get(Panel::Chats)
            .size
    };
    let composer = |app: &DemoApp| app.rect("Write a message").left();
    let before = composer(&app);
    app.theme_is(
        "[colors]\n'surface.window' = '#010203'\n[fonts]\nsize = 20\n[panels.chats]\nsize = 400",
    );
    app.shows(&["Theme applied", "Notice how short"]);
    assert_eq!(width(&app), 400.0);
    assert_eq!(composer(&app), before + 100.0);
    assert_eq!(NightPalette::surface(), egui::Color32::from_rgb(1, 2, 3));
    assert_eq!(Size::body(), 20.0);

    // A file that breaks changes nothing, and says so
    app.theme_is("[panels.chats");
    app.shows(&["The theme stays as it was"]);
    assert_eq!(composer(&app), before + 100.0);
    app.theme_is("");
    assert_eq!(composer(&app), before);
}

#[test]
fn an_element_has_its_own_font() {
    let mut app = DemoApp::in_chat("Alice");
    let height = |app: &DemoApp| app.rect("Notice how short").height();
    let before = height(&app);
    // No system has this family: the text is drawn with the app's
    app.theme_is("[fonts.message]\nfamily = 'No Such Font'\nsize = 40\nbold = true");
    app.shows(&["Theme applied"]);
    assert!(height(&app) > before * 1.5);
}

#[test]
fn controls_look_as_the_theme_says() {
    let mut app = DemoApp::in_chat("Alice");
    let text = |app: &DemoApp| app.rect("Notice how short");
    let button = |app: &DemoApp| app.rect("send");
    let (before, small) = (text(&app), button(&app));
    app.theme_is(
        "[controls.bubble_in]\npadding = [40, 30]\nradius = 0\nforeground = '#ff0000'\n\
         [controls.icon_button]\npadding = 12\nbackground = 'accent.primary'\n\
         [controls.input]\nbackground = '#000000'\npadding = [20, 10]\n\
         [controls.badge]\nbackground = '#00ff00'\n\
         [controls.chat_row]\npadding = [4, 20]\nborder = '#ffffff'\n\
         [controls.menu]\nradius = 0\nhover = '#0000ff'",
    );
    app.shows(&["Theme applied"]);
    assert_eq!(text(&app).left(), before.left() + 29.0);
    assert_eq!(small.width(), 34.0);
    assert_eq!(button(&app).width(), 44.0);
}

#[test]
fn a_title_is_in_the_middle_of_its_panel() {
    let mut app = DemoApp::in_chat("UI Design Notes");
    let middle = |app: &DemoApp| app.rect("info").center().y;
    for size in [14, 20] {
        app.theme_is(&format!(
            "[fonts.panel_title]\nsize = {size}\n[fonts.panel_subtitle]\nsize = {size}"
        ));
        let nodes = app.harness.query_all_by_role(Role::Label);
        let over = nodes.map(|node| node.rect());
        let header = app.rect("info").y_range().expand(11.0);
        let lines: Vec<_> = over
            .filter(|rect| header.contains(rect.center().y))
            .collect();
        assert_eq!(lines.len(), 2);
        let gap = (lines[0].top() + lines[1].bottom()) / 2.0 - middle(&app);
        assert!(gap.abs() < 1.5, "{lines:?}");
    }
}

#[test]
fn panels_are_where_the_theme_puts_them() {
    let mut app = DemoApp::in_chat("UI Design Notes");
    let left = |app: &DemoApp, text| app.rect(text).left();
    let top = |app: &DemoApp, text| app.rect(text).top();
    assert!(left(&app, "Search") < left(&app, "info"));
    assert!(top(&app, "info") < top(&app, "Write a message"));
    app.theme_is(
        "[panels.chats]\nside = 'right'\n[panels.folders]\nside = 'right'\nsize = 200\n\
         [panels.header]\nside = 'bottom'\norder = 9\n[panels.composer]\nside = 'top'\n\
         [panels.status]\nside = 'top'\nstyle = 'bar'",
    );
    assert!(left(&app, "Search") > left(&app, "info"));
    assert!(
        left(&app, "Unread") > left(&app, "Search"),
        "the folders are at the edge"
    );
    assert!(top(&app, "info") > top(&app, "Write a message"));
    assert!(top(&app, "Theme applied") < top(&app, "Search"));
    // Beside the chat list now, and the chat is still between
    app.click("info");
    app.shows(&["Write a message"]);
}

#[test]
fn a_hidden_panel_is_gone_until_it_is_needed() {
    let mut app = DemoApp::in_chat("Alice");
    app.theme_is(
        "[panels]\nfolders.visible = false\nchats.visible = false\nheader.visible = false\n\
         pinned.visible = false\ncomposer.visible = false\nstatus.visible = false",
    );
    for text in [
        "Search",
        "Unread",
        "info",
        "Write a message",
        "Theme applied",
    ] {
        app.hides(text);
    }
    app.shows(&["Notice how short"]);
    let space = app.place("Notice how short") + egui::vec2(400.0, 0.0);
    app.press_mouse(space, PointerButton::Primary, Modifiers::CTRL);
    app.shows(&["Forward (1)", "Cancel"]);
}

#[test]
fn a_panel_has_the_buttons_the_theme_lists() {
    let mut app = DemoApp::in_chat("Alice");
    app.theme_is(
        "[buttons.next]\ntext = 'Next chat'\naction = 'next_chat'\n\
         [buttons.keys]\nicon = 'info'\ntext = 'Keys'\naction = 'shortcuts'\n\
         [buttons.send]\ntext = 'Send it'\n\
         [panels.header]\nleft = ['next']\nright = ['menu']\n\
         [panels.folders]\nright = ['main_menu']\nleft = []\n\
         [panels.chats]\nright = ['keys']\n[panels.composer]\nleft = []\nright = ['send']",
    );
    for gone in ["attach", "paste", "emoji", "bell"] {
        app.hides(gone);
    }
    assert!(app.rect("Keys").left() > app.rect("Search").left());
    assert!(app.rect("menu").top() > app.rect("Unread").bottom());
    app.click("Write a message");
    app.type_text("hello");
    app.click("Send it");
    assert_eq!(sent_texts(&mut app), ["hello"]);
    app.click("Keys");
    app.shows(&["Shortcuts"]);
    app.click("close");
    app.click("Next chat");
    assert!(
        !app.harness
            .state()
            .session
            .chat_vm(true)
            .unwrap()
            .header
            .title
            .contains("Alice")
    );
}

#[test]
fn the_picker_opens_without_its_button() {
    let mut app = DemoApp::in_chat("Alice");
    app.theme_is("[panels.composer]\nright = []");
    app.harness.state_mut().out.push(Action::TogglePicker);
    app.settle();
    app.shows(&["Emoji", "Stickers"]);
    app.press("Escape");
    app.hides("Stickers");
}

#[test]
fn settings_opens_in_modal_with_categories_and_back_navigation() {
    let mut app = DemoApp::in_chat("Alice");
    app.harness
        .state_mut()
        .out
        .push(Action::Open(tgrs_app::session::Open::Settings(
            tgrs_app::session::overlay::SettingsPage::Root,
        )));
    app.settle();
    app.shows(&[
        "Settings",
        "Privacy & security",
        "Advanced",
        "Shortcuts & guide",
    ]);
    app.click("Advanced");
    app.shows(&["Storage & cache", "Downloads"]);
    app.click("back");
    app.shows(&["Privacy & security", "Notifications"]);
    app.press("Escape");
    app.hides("Privacy & security");
}

#[test]
fn right_clicking_send_offers_send_without_sound() {
    let mut app = DemoApp::in_chat("Alice");
    app.click("Write a message");
    app.type_text("quiet");
    app.right_click("send");
    app.shows(&["Send without sound"]);
    app.click("Send without sound");
    let sent: Vec<_> = app
        .sent()
        .into_iter()
        .filter_map(|cmd| match cmd {
            BackendCommand::SendMessage { text, silent, .. } => Some((text, silent)),
            _ => None,
        })
        .collect();
    assert_eq!(sent, [("quiet".to_owned(), true)]);
}
