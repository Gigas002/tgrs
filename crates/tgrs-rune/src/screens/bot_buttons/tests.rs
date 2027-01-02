use tgrs_app::bridge::BackendCommand;
use tgrs_client::model::{
    InlineButton, InlineButtonAction, MessageEntry, ReplyMarkup, TdMessageSender,
};

use crate::app::test_support::DemoApp;

/// The app with this `theme`, and what a bot asks last in the open chat.
fn asked(theme: &str) -> DemoApp {
    let says = |id: i64, text: &str, markup| {
        let bot = TdMessageSender::User(101);
        let entry = MessageEntry::plain(id, bot, text, 1_797_314_300);
        entry.with_reply_markup(Some(markup))
    };
    let button = |text: &str| InlineButton {
        text: text.to_owned(),
        action: InlineButtonAction::Callback(text.as_bytes().to_vec()),
    };
    let under = vec![
        vec![button("Yes"), button("Certainly not")],
        vec![button("Later")],
    ];
    let rows = ["Left Right", "Below"].map(|row| row.split(' ').map(str::to_owned).collect());
    let answers = ReplyMarkup::ReplyKeyboard {
        rows: rows.to_vec(),
        one_time: false,
        placeholder: String::new(),
    };
    let messages = vec![
        says(900, "Go on?", ReplyMarkup::InlineKeyboard(under)),
        says(901, "Where?", answers),
    ];
    DemoApp::showing(theme, messages)
}

/// The numbers are `msgBotKbButton` and `botKbButton` of Telegram Desktop's `chat.style`.
#[test]
fn a_theme_puts_the_buttons_of_bots_in_rows_from_side_to_side() {
    let app = asked("base = 'tdesktop'");
    let [yes, no, later] = ["button-0-0", "button-0-1", "button-1-0"].map(|key| app.rect_of(key));
    assert_eq!((yes[2], yes[3]), (no[2], 36.0));
    assert_eq!((no[0], no[1]), (yes[0] + yes[2] + 2.0, yes[1]));
    assert_eq!((later[0], later[1]), (yes[0], yes[1] + 36.0 + 2.0));
    assert_eq!(later[2], 2.0 * yes[2] + 2.0);
    // The bubble over them is as wide, with the time at its right
    let [x, y, _, height] = app.rect("Go on?");
    assert_eq!((x, y + height + 8.0 + 2.0), (yes[0] + 11.0, yes[1]));

    let [left, right, below] = ["Left", "Right", "Below"].map(|says| app.rect(says));
    let field = app.rect("Write a message");
    assert!(left[1] > field[1] + field[3], "{left:?} {field:?}");
    assert!(left[1] == right[1] && below[1] > left[1] + 38.0);
}

#[test]
fn the_buttons_of_bots_are_small_and_over_the_field_without_a_theme() {
    let app = asked("");
    let [question, yes, later] = ["Go on?", "Yes", "Later"].map(|says| app.rect(says));
    assert!(question[1] < yes[1] && yes[1] < later[1]);
    assert!(later[2] < 60.0, "{later:?}");
    assert!(app.rect("Below")[1] < app.rect("Write a message")[1]);
}

#[test]
fn a_press_on_a_button_of_a_bot_tells_it() {
    let mut app = asked("[chat]\nbot_buttons = 'wide'");
    app.sent();
    app.click("Later");
    let sent = app.sent();
    let told = |command: &BackendCommand| matches!(command, BackendCommand::PressBotCallback { data, .. } if data == b"Later");
    assert!(sent.iter().any(told), "{sent:?}");
    app.click("Below");
    let sent = app.sent();
    let answered = |command: &BackendCommand| matches!(command, BackendCommand::SendMessage { text, .. } if text == "Below");
    assert!(sent.iter().any(answered), "{sent:?}");
}
