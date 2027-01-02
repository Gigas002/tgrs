use std::{sync::Arc, time::Duration};

use rune::{ChromeInsets, ImageCache, Shell};
use tgrs_app::{
    bridge::{AuthAnswer, AuthPrompt, BackendCommand, BackendEvent, OwnFile},
    session::{Action, Input},
    theme::Theme,
};
use tgrs_client::{CodeSent, ConnectionState, LoginDetails};
use tgrs_rune_ui::tokens::{NightPalette, Size};

use super::{input_key, test_support::DemoApp};

fn sent_texts(app: &mut DemoApp) -> Vec<String> {
    let texts = app.sent().into_iter().filter_map(|command| match command {
        BackendCommand::SendMessage { text, .. } => Some(text),
        _ => None,
    });
    texts.collect()
}

fn copied(app: &mut DemoApp) -> Option<String> {
    app.sent().into_iter().find_map(|command| match command {
        BackendCommand::CopyText(text) => Some(text),
        _ => None,
    })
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
    assert!(app.runtime.state.session.composer.text.is_empty());
}

#[test]
fn shift_enter_starts_a_line_and_ctrl_b_marks_bold() {
    let mut app = DemoApp::in_chat("Alice");
    app.click("Write a message");
    app.type_text("one");
    app.press("shift+Enter ctrl+b");
    app.type_text("two");
    app.press("Enter");
    assert_eq!(sent_texts(&mut app), ["one\n**two**"]);
}

#[test]
fn a_shortcut_doesnt_write_its_letter() {
    let mut app = DemoApp::in_chat("Alice");
    app.click("Write a message");
    app.type_text("draft");
    app.press("ctrl+f");
    app.shows(&["Search messages"]);
    app.type_text("HOLLOW");
    app.press("Enter");
    let session = &app.runtime.state.session;
    assert_eq!(session.overlay.input(), Some("HOLLOW"));
    assert_eq!(session.composer.text, "draft");
    app.press("Escape");
    app.hides("Search messages");
}

#[test]
fn up_edits_the_last_message_when_nothing_is_written() {
    let mut app = DemoApp::in_chat("Alice");
    app.click("Write a message");
    app.type_text("x");
    app.press("Up");
    assert!(app.runtime.state.session.composer_vm().banner.is_none());
    app.press("Enter Up");
    assert!(app.runtime.state.session.composer_vm().banner.is_some());
    assert_eq!(app.runtime.state.session.composer.text, "x");
}

#[test]
fn the_menu_of_a_message_replies_and_a_click_beside_it_closes_it() {
    let mut app = DemoApp::in_chat("Alice");
    app.right_click("Notice how short");
    app.shows(&["Copy text", "Delete for everyone"]);
    app.click_at((500.0, 100.0));
    app.hides("Copy text");
    app.right_click("Notice how short");
    app.click("Reply");
    app.hides("Copy text");
    assert!(app.runtime.state.session.composer_vm().banner.is_some());
}

#[test]
fn the_keyboard_goes_through_the_menu() {
    let mut app = DemoApp::in_chat("Alice");
    app.right_click("Notice how short");
    app.press("Down Enter");
    app.hides("Copy text");
    assert!(app.runtime.state.session.composer_vm().banner.is_some());
    // The composer has it now
    app.type_text("answer");
    app.press("Enter");
    assert_eq!(sent_texts(&mut app), ["answer"]);
}

#[test]
fn dragging_over_messages_selects_them() {
    let mut app = DemoApp::in_chat("Alice");
    let from = app.place("Notice how short");
    let to = app.place("render cleanly too");
    app.drag((1080.0, from.1), (1080.0, to.1));
    app.shows(&["Forward (2)", "Delete (2)"]);
    app.click("Cancel");
    app.hides("Forward (2)");
}

#[test]
fn dragging_over_text_selects_it() {
    let mut app = DemoApp::in_chat("Alice");
    app.click("Write a message");
    let (x, y) = app.place("Hey! Testing");
    app.drag((x, y), (x + 400.0, y));
    app.hides("Forward");
    app.press("ctrl+c");
    let copied = copied(&mut app).unwrap();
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
    assert_eq!(app.runtime.state.session.composer.text, "😂");
    app.shows(&["Stickers"]);
    app.click("emoji");
    app.hides("Stickers");
}

#[test]
fn a_press_beside_the_picker_closes_it() {
    let mut app = DemoApp::in_chat("Alice");
    app.click("emoji");
    app.shows(&["Stickers"]);
    app.click("UI Design Notes");
    app.hides("Stickers");
    app.shows(&["3 members"]);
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

#[cfg(feature = "extended-profile")]
#[test]
fn the_profiles_qr_code_is_a_picture() {
    let mut app = DemoApp::in_chat("Alice");
    app.click("info");
    app.click("Profile QR code");
    let [_, _, width, height] = app.rect("QR code");
    assert!(width == height && width > 200.0, "{width} x {height}");
    // No line of it is written
    app.hides("▀");
}

#[test]
fn the_button_in_the_header_opens_the_chats_menu() {
    let mut app = DemoApp::in_chat("Alice");
    app.click("more");
    app.shows(&["View profile"]);
    app.press("Escape");
    app.hides("View profile");
}

#[test]
fn dropped_files_are_asked_about() {
    let mut app = DemoApp::in_chat("Alice");
    app.drop_files(&["/tmp/photo.png"]);
    app.shows(&["photo.png"]);
}

#[test]
fn a_password_is_shown_only_when_asked_for() {
    let mut app = DemoApp::new();
    app.backend_says(BackendEvent::AuthPrompt(AuthPrompt::Password));
    app.runtime.click(input_key(Input::Auth));
    app.type_text("secret");
    assert_eq!(app.runtime.state.session.auth.input, "secret");
    // Never for screen readers; on the screen as dots until then
    app.hides("secret");
    app.hides("eye_off");
    app.click("eye");
    app.shows(&["eye_off"]);
    assert!(app.runtime.state.show_secret);
    app.theme_is("[forms]\nreveal = false");
    app.hides("eye");
    app.hides("secret");
}

#[test]
fn a_notice_goes_away_by_itself() {
    let mut app = DemoApp::in_chat("Alice");
    app.backend_says(BackendEvent::Status("Sent".to_owned(), false));
    app.wait(Duration::from_secs(4));
    // Over the messages, and not over the field
    let [.., top, _, height] = app.rect("Sent");
    assert!(top + height < app.rect_of("composer")[1]);
    app.wait(Duration::from_secs(1));
    app.hides("Sent");
    app.theme_is("[panels.status]\nseconds = 1.5");
    app.backend_says(BackendEvent::Status("Sent".to_owned(), false));
    app.wait(Duration::from_millis(1500));
    app.hides("Sent");
}

#[test]
fn a_theme_has_notices_in_the_middle_that_fade() {
    let mut app = DemoApp::in_chat("Alice");
    let nothing = || BackendEvent::UnreadCount(0);
    let sent = || BackendEvent::Status("Sent".to_owned(), false);
    app.backend_says(sent());
    app.time_flies(Duration::from_secs(5));
    assert_eq!(app.meanwhile(nothing(), ["Sent", ""])[0], None);
    app.theme_is("[panels.status]\nplace = 'middle'\n[motion]\nnotices = 'fade'");
    app.backend_says(sent());
    assert_eq!(app.place("Sent"), (550.0, 400.0));
    app.time_flies(Duration::from_secs(5));
    let leaves = true;
    assert_eq!(
        app.meanwhile(nothing(), ["Sent", ""])[0],
        Some(((0.0, 0.0), leaves))
    );
    app.hides("Sent");
}

#[test]
fn a_theme_puts_a_line_under_the_fields_of_forms() {
    let mut app = DemoApp::new();
    app.backend_says(BackendEvent::AuthPrompt(AuthPrompt::Registration));
    let (first, last) = (input_key(Input::Auth), input_key(Input::AuthSecondary));
    let boxed = app.rect_of(first);
    app.theme_is("[forms]\nfields = 'underlined'\ntext_size = 16");
    assert_ne!(app.rect_of(first), boxed);
    // What a field is for: over the text of the one typed in, and in the place of the other's
    let over = |app: &DemoApp, purpose: &str, field: &str| {
        let bottom = app.rect(purpose)[1] + app.rect(purpose)[3];
        bottom <= app.rect_of(field)[1]
    };
    assert!(over(&app, "First name", first) && !over(&app, "Last name", last));
    app.type_text("Ferris");
    app.runtime.click(last);
    app.settle();
    assert!(over(&app, "First name", first) && over(&app, "Last name", last));
    assert_eq!(app.runtime.state.session.auth.input, "Ferris");
    // An example is gone once something is typed
    app.backend_says(BackendEvent::AuthPrompt(AuthPrompt::Code));
    app.type_text("4");
    assert!(!over(&app, "12345", first));
    app.theme_is("");
    app.backend_says(BackendEvent::AuthPrompt(AuthPrompt::Registration));
    assert_eq!(app.rect_of(first), boxed);
}

#[test]
fn a_theme_lays_signing_in_out_over_the_window() {
    let mut app = DemoApp::new();
    app.backend_says(BackendEvent::AuthPrompt(AuthPrompt::Login));
    let button = app.rect("Start Messaging");
    let theme =
        "[sign_in]\nlayout = 'page'\nwidth = 300\nwide_buttons = true\nnumbered_steps = true";
    app.theme_is(theme);
    // Where Telegram Desktop has it in a window as high: the step is 406 high
    assert_eq!(
        app.rect_of("auth-start"),
        [400.0, 197.0 + 266.0, 300.0, 42.0]
    );
    app.backend_says(BackendEvent::AuthPrompt(AuthPrompt::QrCode {
        link: "tg://login?token=x".into(),
    }));
    app.shows(&["Scan From Mobile Telegram", "1.", "2.", "3.", "Unofficial"]);
    // The codes of the other look are larger: what is under them makes room
    let [_, top, _, height] = app.rect("QR code");
    let title = app.rect("Scan From Mobile Telegram")[1];
    assert!(title >= top + height + 10.0, "{title} is too close");
    app.hides("Scan QR Code");
    app.backend_says(BackendEvent::AuthPrompt(AuthPrompt::Password));
    let [x, y, width, _] = app.rect_of("submit");
    assert_eq!([x, y, width], [400.0, 463.0, 300.0]);
    // A cover needs space at the top, and goes with the card as well
    app.backend_says(BackendEvent::AuthPrompt(AuthPrompt::Login));
    app.theme_is(&format!("{theme}\ncover = true"));
    assert_eq!(app.rect_of("auth-start")[1], 463.0 + 26.0);
    app.theme_is("[sign_in]\ncover = true");
    assert_eq!(app.rect("Start Messaging")[1], button[1] + 104.0);
    // Each part is for itself: the card with the list
    app.theme_is("[sign_in]\nnumbered_steps = true");
    app.backend_says(BackendEvent::AuthPrompt(AuthPrompt::QrCode {
        link: "tg://login?token=x".into(),
    }));
    app.shows(&["Scan QR Code", "3."]);
    app.theme_is("");
    app.backend_says(BackendEvent::AuthPrompt(AuthPrompt::Login));
    assert_eq!(app.rect("Start Messaging"), button);
}

#[test]
fn a_page_has_what_helps_with_its_field_under_it() {
    let mut app = DemoApp::new();
    let theme = "[sign_in]\nlayout = 'page'\nwide_buttons = true\n";
    app.theme_is(&format!(
        "{theme}[forms]\nfields = 'underlined'\ntext_size = 16"
    ));
    let details = LoginDetails {
        code: Some(CodeSent {
            by_app: true,
            ..CodeSent::default()
        }),
        password_hint: Some("a pet".into()),
        ..LoginDetails::default()
    };
    app.backend_says(BackendEvent::AuthDetails(details));
    // The step begins at 197, and its left at 400; the field is 61 high
    app.backend_says(BackendEvent::AuthPrompt(AuthPrompt::Code));
    let [x, y, ..] = app.rect("Send code via SMS");
    assert_eq!((x, y), (404.0, 197.0 + 96.0 + 61.0 + 24.0));
    app.backend_says(BackendEvent::AuthPrompt(AuthPrompt::Password));
    app.hides("Send code via SMS");
    let [x, y, ..] = app.rect("Hint: a pet");
    assert_eq!((x, y), (404.0, 197.0 + 151.0));
    app.backend_says(BackendEvent::AuthError("Wrong".into()));
    assert_eq!(app.rect("Wrong")[..2], [404.0, 197.0 + 220.0]);
    app.backend_says(BackendEvent::AuthPrompt(AuthPrompt::Registration));
    app.shows(&["Your Info", "Sign Up"]);
}

#[test]
fn a_theme_has_a_cell_for_each_digit_of_a_code() {
    let mut app = DemoApp::new();
    app.theme_is("[sign_in]\nlayout = 'page'\nwide_buttons = true\ncode = 'cells'");
    let details = LoginDetails {
        code: Some(CodeSent {
            length: 5,
            by_app: true,
            ..CodeSent::default()
        }),
        ..LoginDetails::default()
    };
    app.backend_says(BackendEvent::AuthDetails(details));
    app.backend_says(BackendEvent::AuthPrompt(AuthPrompt::Code));
    // Where Telegram Desktop has them: the step begins at 197, and its left at 400
    let top = 197.0 + 96.0 + 18.0;
    assert_eq!(app.rect_of("cell 0"), [405.0, top, 40.0, 50.0]);
    assert_eq!(app.rect_of("cell 4"), [605.0, top, 40.0, 50.0]);
    assert_eq!(app.rect("Send code via SMS")[1], top + 50.0 + 24.0);

    let code = |app: &DemoApp| app.runtime.state.session.auth.input.clone();
    let shaken = |app: &DemoApp| app.runtime.state.session.auth.shaken;
    app.type_text("12x");
    assert_eq!(code(&app), "12");
    assert_eq!((shaken(&app).times, shaken(&app).cell), (1, Some(2)));
    app.press("Enter");
    assert_eq!((shaken(&app).times, app.sent().len()), (2, 0), "too short");
    // Another digit takes the place of the one in the cell
    app.runtime.click("cell 0");
    app.type_text("34");
    assert_eq!(code(&app), "34");
    app.press("Backspace");
    app.type_text("567");
    assert_eq!(code(&app), "3567");
    assert!(app.sent().is_empty());
    app.type_text("8");
    let given = |code: &str| BackendCommand::Auth(AuthAnswer::Text(code.into()));
    assert_eq!(app.sent(), [given("35678")], "the last digit sends them");

    app.backend_says(BackendEvent::AuthPrompt(AuthPrompt::Code));
    app.backend_says(BackendEvent::AuthError("Wrong".into()));
    assert_eq!((code(&app).as_str(), shaken(&app).cell), ("", None));
    app.runtime.paste("Login code: 24680. Don't share it");
    app.settle();
    assert_eq!(app.sent(), [given("24680")]);
    app.theme_is("");
    assert_eq!(app.rect_of(input_key(Input::Auth))[2], 420.0 - 2.0 * 28.0);
}

#[test]
fn a_theme_has_settings_before_signing_in() {
    let mut app = DemoApp::new();
    let ask = |prompt| BackendEvent::AuthPrompt(prompt);
    app.theme_is("[sign_in]\nlayout = 'page'\nsettings = true");
    app.backend_says(ask(AuthPrompt::Login));
    app.hides("SETTINGS");
    app.click("Start Messaging");
    let [x, y, width, height] = app.rect_of("auth-settings");
    assert_eq!([x + width, y, height], [1100.0 - 10.0, 10.0, 34.0]);
    app.click("SETTINGS");
    app.shows(&["Connection type", "Direct", "Theme"]);
    let box_height = app.rect_of("modal-card")[3];
    assert!((200.0..400.0).contains(&box_height), "{box_height}");
    // The notice that there is another theme goes away
    app.wait(Duration::from_secs(5));
    app.click("Theme");
    let theme = BackendCommand::OpenOwnFile(OwnFile::Theme);
    assert!(app.sent().contains(&theme));
    app.click("Shortcuts & guide");
    app.hides("Connection type");
    assert_eq!(app.rect_of("modal-card")[3], 520.0, "as high as it gets");
    app.click("back");
    app.shows(&["Connection type"]);
    app.press("Escape");
    app.hides("Connection type");
    // They are gone with the pages they belong to
    app.click("SETTINGS");
    app.backend_says(ask(AuthPrompt::Ready));
    app.hides("Connection type");
    app.theme_is("");
    app.backend_says(ask(AuthPrompt::Password));
    app.hides("SETTINGS");
}

#[test]
fn a_theme_slides_from_page_to_page() {
    let mut app = DemoApp::new();
    let phone = "Your Phone Number";
    let password = "Cloud password check";
    let ask = |prompt| BackendEvent::AuthPrompt(prompt);
    app.theme_is("[sign_in]\nlayout = 'page'");
    app.backend_says(ask(AuthPrompt::Login));
    app.click("Start Messaging");
    let ways = app.meanwhile(ask(AuthPrompt::Password), [phone, password]);
    assert_eq!(ways, [None, Some(((0.0, 0.0), false))], "at once");

    app.theme_is("[sign_in]\nlayout = 'page'\ncover = true\n[motion]\npages = 'slide'");
    app.backend_says(ask(AuthPrompt::Login));
    let [before, after] = app.meanwhile(ask(AuthPrompt::Password), [phone, password]);
    let (Some(((left, _), true)), Some(((right, _), false))) = (before, after) else {
        panic!("{before:?} should leave, and {after:?} come");
    };
    assert!(left < 0.0 && right > 0.0, "{left} {right}");
    app.shows(&[password]);
    app.hides(phone);

    // Back to the start page, whose cover goes away over the window
    app.click_at((30.0, 30.0));
    app.shows(&[phone]);
    app.click_at((30.0, 30.0));
    assert_eq!(app.rect_of("cover"), [0.0, 0.0, 1100.0, 208.0]);
    app.backend_says(ask(AuthPrompt::Login));
    app.shows(&["tgrs"]);
    let [before, after] = app.meanwhile(ask(AuthPrompt::Password), ["tgrs", password]);
    let (Some((_, true)), Some(((x, y), false))) = (before, after) else {
        panic!("{before:?} should leave, and {after:?} come");
    };
    assert!(x == 0.0 && y > 0.0, "{x} {y}");
}

#[test]
fn a_theme_starts_signing_in_without_a_connection() {
    let mut app = DemoApp::new();
    app.theme_is("[sign_in]\nstart_at_once = true\ncover = true");
    app.backend_says(BackendEvent::AuthPrompt(AuthPrompt::Connecting));
    app.shows(&["Connecting to Telegram"]);
    let details = LoginDetails {
        leaves_qr: true,
        ..Default::default()
    };
    app.backend_says(BackendEvent::SignInNeeded(details));
    // The connection is told in the corner
    let height = |app: &DemoApp| app.rect_of("connection-corner")[3];
    app.backend_says(BackendEvent::ConnectionState(ConnectionState::Connecting));
    let [x, y, width, _] = app.rect_of("connection-corner");
    assert_eq!([x, y, width, height(&app)], [7.0, 763.0, 30.0, 30.0]);
    app.point_at((20.0, 780.0));
    assert!(app.rect_of("connection-corner")[2] > 60.0, "in words");
    app.point_at((400.0, 400.0));
    assert_eq!(app.rect_of("connection-corner")[2], 30.0);
    let offline = BackendEvent::ConnectionState(ConnectionState::WaitingForNetwork);
    app.backend_says(offline);
    app.shows(&["Waiting for network"]);

    app.click("Start Messaging");
    // The plate is there already, and as large as with the code
    let plate = app.rect("Waiting for the QR code");
    assert_eq!(plate[2..], [240.0, 240.0]);
    app.backend_says(BackendEvent::AuthPrompt(AuthPrompt::Login));
    assert_eq!(app.rect("Waiting for the QR code"), plate);
    app.backend_says(BackendEvent::AuthPrompt(AuthPrompt::QrCode {
        link: "tg://login?token=x".into(),
    }));
    app.hides("Waiting for the QR code");
    assert_eq!(app.rect("QR code"), plate);
    app.backend_says(BackendEvent::ConnectionState(ConnectionState::Connected));
    app.hides("Waiting for network");
}

#[test]
fn a_theme_gives_the_calling_code_its_own_field() {
    let mut app = DemoApp::new();
    app.theme_is("[sign_in]\nphone = 'split'\n[forms]\nfields = 'underlined'\ntext_size = 16");
    app.backend_says(BackendEvent::AuthPrompt(AuthPrompt::Login));
    app.click("Start Messaging");
    app.shows(&["USA", "+1"]);
    let code = input_key(Input::AuthCallingCode);
    assert_eq!(app.rect_of("country-toggle")[3], 61.0);
    let number = |app: &DemoApp| app.runtime.state.session.auth.input.clone();
    app.type_text("5551234");
    assert_eq!(number(&app), "555 123 4");
    // In the middle, before the 3, the caret stays behind what was typed
    app.press("Left Left Left");
    app.type_text("98");
    assert_eq!(number(&app), "555 129 834");
    // Three digits are no code: the third goes on in the number
    app.runtime.click(code);
    app.press("End");
    app.type_text("23");
    assert_eq!(app.runtime.state.session.auth.calling_code, "+1");
    assert_eq!(number(&app), "235 551 29834");
}

#[test]
fn a_theme_puts_the_countries_into_a_box() {
    let mut app = DemoApp::new();
    app.theme_is("[sign_in]\ncountries = 'box'\nphone = 'split'");
    app.backend_says(BackendEvent::AuthPrompt(AuthPrompt::Login));
    app.click("Start Messaging");
    let code = |app: &DemoApp| app.runtime.state.session.auth.calling_code.clone();
    app.click("USA");
    assert_eq!(app.rect_of("country-box"), [390.0, 103.0, 320.0, 594.0]);
    // What is searched for is typed at once, and `Enter` takes the first
    app.type_text("ger");
    app.shows(&["Germany"]);
    app.hides("Andorra");
    app.press("Enter");
    app.hides("Select Country");
    assert_eq!(code(&app), "+49");
    app.click("Germany");
    app.click("Andorra");
    assert_eq!(code(&app), "+376");
    // It closes without a choice as well
    for how in ["Close", "Escape", "beside"] {
        app.click("Andorra");
        app.shows(&["Select Country"]);
        match how {
            "Escape" => app.press("Escape"),
            "beside" => app.click_at((20.0, 400.0)),
            button => app.click(button),
        }
        let open = app.runtime.state.session.auth.country_picker_open;
        assert!(!open, "{how} leaves it open");
        app.hides("Select Country");
    }
    assert_eq!(code(&app), "+376");
}

/// The QR code that is shown gets the theme's mark and size, and loses them with the theme.
fn takes_the_themes_mark(app: &mut DemoApp) {
    let plain = app.rect("QR code");
    assert_eq!(plain[2..], [240.0, 240.0]);
    app.theme_is("[qr]\nmark = true\nsize = 180\nmargin = 12");
    // Whole pixels for each of the modules
    let modules = app.runtime.state.session.qr().unwrap().width() as f32;
    let side = (180.0 / modules).floor() * modules + 24.0;
    assert_eq!(app.rect("QR code")[2..], [side, side]);
    assert!(app.runtime.state.session.config().qr.marked);
    app.theme_is("");
    assert_eq!(app.rect("QR code"), plain);
    assert!(!app.runtime.state.session.config().qr.marked);
}

#[test]
fn a_theme_puts_the_mark_into_every_qr_code() {
    let mut app = DemoApp::new();
    app.backend_says(BackendEvent::AuthPrompt(AuthPrompt::QrCode {
        link: "tg://login?token=x".into(),
    }));
    takes_the_themes_mark(&mut app);

    #[cfg(feature = "extended-profile")]
    {
        let mut app = DemoApp::in_chat("Alice");
        app.click("info");
        app.click("Profile QR code");
        takes_the_themes_mark(&mut app);
    }
}

#[test]
fn a_long_chat_scrolls_and_the_button_goes_back_down() {
    let mut app = DemoApp::in_chat("Alice");
    app.click("Write a message");
    app.runtime.paste("line\n".repeat(60) + "end");
    app.press("Enter");
    app.shows(&["end"]);
    app.hides("Hey! Testing");
    app.hides("down");
    app.wheel((700.0, 400.0), 5000.0);
    app.shows(&["Hey! Testing", "down"]);
    app.click("down");
    app.hides("Hey! Testing");
    app.hides("down");
}

#[test]
fn a_saved_theme_is_drawn_at_once() {
    let mut app = DemoApp::in_chat("Alice");
    let composer = |app: &DemoApp| app.rect("Write a message")[0];
    let before = composer(&app);
    app.theme_is(
        "[colors]\n'surface.window' = '#010203'\n[fonts]\nsize = 20\n[panels.chats]\nsize = 400",
    );
    app.shows(&["Theme applied", "Notice how short"]);
    assert_eq!(composer(&app), before + 100.0);
    assert_eq!(NightPalette::surface(), rune::Color::srgba(0x0102_03ff));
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
    let height = |app: &DemoApp| app.rect("Notice how short")[3];
    let before = height(&app);
    let name = app.rect("Alice")[3];
    app.theme_is("[fonts.message]\nsize = 28");
    assert!(height(&app) > before * 1.5);
    assert_eq!(app.rect("Alice")[3], name);
}

#[test]
fn a_theme_styles_the_controls() {
    let mut app = DemoApp::in_chat("Alice");
    let text = |app: &DemoApp| app.rect("Notice how short");
    let send = |app: &DemoApp| app.rect("send")[2];
    let (before, small) = (text(&app)[0], send(&app));
    app.theme_is("[controls.bubble_in]\npadding = [40, 30]\n[controls.icon_button]\npadding = 12");
    assert_eq!(text(&app)[0], before + 40.0 - Size::bubble_x());
    assert_eq!((small, send(&app)), (34.0, 44.0));
}

#[test]
fn a_theme_has_its_own_background() {
    let mut app = DemoApp::in_chat("Alice");
    let state = &mut app.runtime.state;
    state.images = Some(ImageCache::new(Arc::new(|| {})));
    let mut theme = Theme::default();
    theme.background.image = Some("wall.png".into());
    state.follow_theme(theme);
    assert!(state.background.is_some());
    state.follow_theme(Theme::default());
    assert!(state.background.is_none());
}

#[test]
fn panels_are_where_the_theme_puts_them() {
    let mut app = DemoApp::in_chat("UI Design Notes");
    let left = |app: &DemoApp, text| app.rect(text)[0];
    let top = |app: &DemoApp, text| app.rect(text)[1];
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
    assert!(app.rect("Keys")[0] > app.rect("Search")[0]);
    assert!(app.rect("menu")[1] > app.rect("Unread")[1]);
    app.click("Write a message");
    app.type_text("hello");
    app.click("Send it");
    assert_eq!(sent_texts(&mut app), ["hello"]);
    app.click("Keys");
    app.shows(&["Shortcuts"]);
    app.click("close");
    app.click("Next chat");
    let chat = app.runtime.state.session.chat_vm(true).unwrap();
    assert!(!chat.header.title.contains("Alice"));
}

#[test]
fn the_picker_opens_without_its_button() {
    let mut app = DemoApp::in_chat("Alice");
    app.theme_is("[panels.composer]\nright = []");
    app.runtime.state.dispatch_later([Action::TogglePicker]);
    app.settle();
    app.shows(&["Emoji", "Stickers"]);
}

#[test]
fn settings_opens_in_modal_with_categories_and_back_navigation() {
    let mut app = DemoApp::in_chat("Alice");
    app.runtime
        .state
        .dispatch_later([Action::Open(tgrs_app::session::Open::Settings(
            tgrs_app::session::overlay::SettingsPage::Root,
        ))]);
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

#[test]
fn send_with_ctrl_enter_inserts_newline_on_enter_and_sends_on_ctrl_enter() {
    let mut app = DemoApp::in_chat("Alice");
    app.runtime.state.dispatch(Action::ToggleSendWithCtrlEnter);
    app.click("Write a message");
    app.type_text("line1");
    app.press("Enter");
    assert!(
        sent_texts(&mut app).is_empty(),
        "plain Enter must insert a newline when send_with_ctrl_enter is enabled"
    );
    app.type_text("line2");
    app.press("ctrl+Enter");
    assert_eq!(sent_texts(&mut app), ["line1\nline2"]);
}

#[test]
fn ctrl_q_requests_window_quit() {
    let mut app = DemoApp::in_chat("Alice");
    assert!(!app.runtime.state.asked.quit);
    app.runtime.state.dispatch(Action::Quit);
    assert!(app.runtime.state.asked.quit);
}

/// Regression: a message had the small picture of that with the same number in another chat.
#[test]
fn small_pictures_are_told_apart_by_what_they_are() {
    let app = DemoApp::new();
    let file = |base64| app.runtime.state.minithumbnail_file(base64, false).unwrap();
    let one = file("b25l");
    assert_eq!(
        (&*one, &*file("dHdv")),
        (b"one".as_slice(), b"two".as_slice())
    );
    assert!(Arc::ptr_eq(&one, &file("b25l")), "it was read twice");
}

#[cfg(feature = "media-preview")]
#[test]
fn decorations_render_and_stay_click_through() {
    let tmp = tempfile::tempdir().unwrap();
    let img_path = tmp.path().join("scanlines.png");
    std::fs::write(
        &img_path,
        [
            0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
            0x00, 0x1f, 0x15, 0xc4, 0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78,
            0x9c, 0x63, 0xf8, 0xcf, 0xc0, 0xf0, 0x1f, 0x00, 0x05, 0x00, 0x01, 0xff, 0x89, 0x99,
            0x3d, 0x1d, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
        ],
    )
    .unwrap();
    let mut app = DemoApp::in_chat("Alice");
    app.runtime.state.images = Some(ImageCache::new(Arc::new(|| {})));
    let toml = format!(
        "[[decorations]]\nimage = '{}'\ntarget = 'window'\nlayer = 'above'\nanchor = 'fill'\nopacity = 0.2\n",
        img_path.display()
    );
    app.theme_is(&toml);
    assert_eq!(app.runtime.state.decorations.len(), 1);
    // The full-window overlay is inert, so typing into the composer underneath still works.
    app.click("Write a message");
    app.type_text("hi");
    assert_eq!(app.runtime.state.session.composer.text, "hi");
    // Clearing the theme evicts decorations cleanly.
    app.theme_is("");
    assert!(app.runtime.state.decorations.is_empty());
}

/// The app in a window whose frame the desktop leaves to it.
fn framed(title: &str) -> DemoApp {
    let mut app = DemoApp::in_chat(title);
    let mut own = ChromeInsets::default();
    own.height = Size::title_bar();
    app.runtime.set_chrome_insets(own);
    app.settle();
    app
}

#[test]
fn the_window_has_a_bar_over_everything_if_the_frame_is_tgrs_s() {
    let app = DemoApp::in_chat("Alice");
    app.hides("Minimize");
    let before = app.rect_of("chat-pane");
    let app = framed("Alice");
    let bar = app.rect_of("window-title");
    assert_eq!(bar, [0.0, 0.0, 1100.0, 24.0]);
    assert_eq!(app.rect("Close"), [1100.0 - 36.0, 0.0, 36.0, 24.0]);
    assert!(app.place("Minimize").0 < app.place("Maximize").0);
    let [x, y, w, h] = app.rect_of("chat-pane");
    assert_eq!([x, y - 24.0, w, h + 24.0], before);
}

#[test]
fn the_bar_fills_the_screen_and_closes_the_window_whatever_is_open() {
    let mut app = framed("Alice");
    app.right_click("Hey! Testing the new GPUI frontend for tgrs?");
    app.shows(&["Reply"]);
    app.click("Maximize");
    assert!(app.runtime.take_toggle_maximized());
    app.runtime.set_maximized(true);
    app.settle();
    app.hides("Maximize");
    app.click("Restore");
    assert!(app.runtime.take_toggle_maximized());
    app.click("Close");
    assert_eq!(app.runtime.take_shell_request(), Some(Shell::Close));
}

#[test]
fn there_is_no_bar_over_the_whole_screen() {
    let mut app = framed("Alice");
    app.runtime.set_full_screen(true);
    app.settle();
    app.hides("Minimize");
}
