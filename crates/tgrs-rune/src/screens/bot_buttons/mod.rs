//! The buttons of bots, in rows from side to side: `[chat] bot_buttons = "wide"`.

use rune::{El, ScrollSpec, col};
use tgrs_app::session::{
    Action,
    view_model::message::{MessageVm, button_mark},
};
use tgrs_assets::Icon;
use tgrs_rune_ui::{
    molecules::{
        bot_buttons::{BotButton, Under, bot_buttons},
        bubble::Bubble,
    },
    tokens::{NightPalette as P, Size},
};

use crate::app::run;

#[cfg(test)]
mod tests;

/// The highest the answers get; more of them are scrolled.
const HIGHEST: f32 = 194.0;

/// `bubble` of `m` with this `look` and the buttons that a bot put under it, and how high those
/// are.
pub(super) fn under_message(bubble: El, m: &MessageVm, look: &Bubble) -> (El, f32) {
    let rows = m.inline_keyboard.iter().map(|buttons| {
        let shown = buttons.iter().map(|button| BotButton {
            label: &button.text,
            icon: button_mark(&button.action).map(Icon::path),
        });
        shown.collect()
    });
    let rows: Vec<Vec<_>> = rows.collect();
    let under = Under::Message(look.corners_of_buttons());
    let buttons = bot_buttons(&rows, under, |shown, [row, at]| {
        shown.on_press(run(Action::PressInlineButton {
            message_id: m.id,
            action: m.inline_keyboard[row][at].action.clone(),
        }))
    });
    let gap = Size::bot_button_gap();
    let high = rows.len() as f32 * (Size::bot_button_height() + gap);
    let shown = col().max_w(look.max_width).shrink().gap(gap);
    let shown = shown.child(bubble).child(buttons.key("inline-keyboard"));
    (shown, high)
}

/// The answers that a bot offers.
pub(super) fn answers(rows: &[Vec<String>]) -> El {
    let shown = rows.iter().map(|labels| {
        let shown = labels.iter().map(|label| BotButton { label, icon: None });
        shown.collect()
    });
    let shown: Vec<Vec<_>> = shown.collect();
    let buttons = bot_buttons(&shown, Under::Field, |button, [row, at]| {
        let answer = Action::SendReplyKeyboardButton(rows[row][at].clone());
        button.on_press(run(answer))
    });
    col()
        .key("reply-keyboard")
        .max_h(HIGHEST)
        .scroll(ScrollSpec::default())
        .fill(P::surface())
        .child(buttons)
}
