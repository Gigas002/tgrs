use super::*;
use crate::model::{MessageEntry, TdMessageSender};

#[test]
fn message_entry_carries_inline_and_reply_keyboards() {
    let kb = ReplyMarkup::InlineKeyboard(vec![vec![
        InlineButton {
            text: "Confirm".to_owned(),
            action: InlineButtonAction::Callback(b"ok:1".to_vec()),
        },
        InlineButton {
            text: "Docs".to_owned(),
            action: InlineButtonAction::Url("https://core.telegram.org".to_owned()),
        },
    ]]);
    let msg = MessageEntry::plain(1, TdMessageSender::User(42), "Choose:", 1_700_000_000)
        .with_reply_markup(Some(kb.clone()));
    assert_eq!(msg.reply_markup(), Some(&kb));
}
