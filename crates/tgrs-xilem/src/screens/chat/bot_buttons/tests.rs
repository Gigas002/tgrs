use tgrs_app::bridge::BackendCommand;
use tgrs_client::model::{
    InlineButton, InlineButtonAction, MessageEntry, ReplyMarkup, TdMessageSender,
};

use crate::test_support::Window;

/// The window with this `theme`, and what a bot asks last in the open chat.
fn asked(theme: &str) -> Window {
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
    Window::showing_all(theme, messages)
}

/// The numbers are `msgBotKbButton` and `botKbButton` of Telegram Desktop's `chat.style`.
#[test]
fn a_theme_puts_the_buttons_of_bots_in_rows_from_side_to_side() {
    let window = asked("base = 'tdesktop'");
    let place = |text| window.place(text).unwrap();
    let [asked, yes, no, later] = ["Go on?", "Yes", "Certainly not", "Later"].map(place);
    // Each says what it does in its middle
    let half = no.center().x - yes.center().x;
    assert_eq!(later.center().x, yes.center().x + half / 2.0);
    assert_eq!(later.center().y - yes.center().y, 36.0 + 2.0);
    assert_eq!(yes.center().y, no.center().y);
    // The bubble over them begins where they do, and is as wide
    let begins = yes.center().x - (half - 2.0) / 2.0;
    assert_eq!(asked.x0, begins + 11.0);
    assert_eq!(asked.x1, begins + 2.0 * half - 2.0 - 11.0);

    let [left, right, below] = ["Left", "Right", "Below"].map(place);
    let field = place("Write a message");
    assert!(left.y0 > field.y1);
    assert_eq!(below.center().y - left.center().y, 38.0 + 10.0);
    // All the width there is but 10 and 14 at its sides; words begin at whole pixels
    let half = (1280.0 - 300.0 - 10.0 - 14.0 - 10.0) / 2.0 + 10.0;
    let [first, second] = [below, right].map(|at| at.center().x - left.center().x);
    assert!((first - half / 2.0).abs() <= 1.0, "{first} {half}");
    assert!((second - half).abs() <= 1.0, "{second} {half}");
}

#[test]
fn the_answers_are_over_the_field_without_a_theme() {
    let window = asked("");
    let place = |text| window.place(text).unwrap();
    assert!(place("Go on?").y1 < place("Yes").y0);
    assert!(place("Below").y1 < place("Write a message").y0);
}

#[test]
fn a_press_on_a_button_of_a_bot_tells_it() {
    let mut window = asked("[chat]\nbot_buttons = 'wide'");
    window.clicks("Later");
    let sent = window.asked();
    let told = |command: &BackendCommand| matches!(command, BackendCommand::PressBotCallback { data, .. } if data == b"Later");
    assert!(sent.iter().any(told), "{sent:?}");
    window.clicks("Below");
    let sent = window.asked();
    let answered = |command: &BackendCommand| matches!(command, BackendCommand::SendMessage { text, .. } if text == "Below");
    assert!(sent.iter().any(answered), "{sent:?}");
}
