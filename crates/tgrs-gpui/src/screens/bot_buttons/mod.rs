//! The buttons of bots, in rows from side to side: `[chat] bot_buttons = "wide"`.

use gpui::{AnyElement, Context, Div, Pixels, Stateful, div, prelude::*, px};
use tgrs_app::session::{
    Action,
    view_model::message::{MessageVm, button_mark},
};
use tgrs_assets::Icon;
use tgrs_gpui_ui::{
    molecules::{
        bot_buttons::{BotButton, Under, bot_buttons},
        bubble::Bubble,
    },
    tokens::{NightPalette, Size},
};

use super::{on_click, on_part_click};
use crate::app::TelegramApp;

/// The highest the answers get; more of them are scrolled.
const HIGHEST: Pixels = px(194.0);

/// `bubble` of `m` with this `look` and the buttons that a bot put under it, and how high those
/// are.
pub(super) fn under_message(
    bubble: AnyElement,
    m: &MessageVm,
    look: &Bubble,
    cx: &Context<TelegramApp>,
) -> (AnyElement, Pixels) {
    let rows = m.inline_keyboard.iter().map(|buttons| {
        let shown = buttons.iter().map(|button| BotButton {
            label: button.text.clone().into(),
            icon: button_mark(&button.action).map(Icon::path),
        });
        shown.collect()
    });
    let rows: Vec<Vec<_>> = rows.collect();
    let under = Under::Message(look.corners_of_buttons());
    let id = format!("msg-ikb-{}", m.id);
    let buttons = bot_buttons(&id, &rows, under, |shown, [row, at]| {
        let press = Action::PressInlineButton {
            message_id: m.id,
            action: m.inline_keyboard[row][at].action.clone(),
        };
        on_part_click(shown, press, cx)
    });
    let gap = Size::bot_button_gap();
    let high = (Size::bot_button_height() + gap) * rows.len() as f32;
    let shown = div().min_w_0().max_w(look.max_width);
    let shown = shown.flex().flex_col().gap(gap);
    let shown = shown.child(bubble).child(buttons);
    (shown.into_any_element(), high)
}

/// The answers that a bot offers.
pub(super) fn answers(rows: &[Vec<String>], cx: &Context<TelegramApp>) -> Stateful<Div> {
    let shown = rows.iter().map(|labels| {
        let shown = labels.iter().map(|label| BotButton {
            label: label.clone().into(),
            icon: None,
        });
        shown.collect()
    });
    let shown: Vec<Vec<_>> = shown.collect();
    let buttons = bot_buttons("reply-kb", &shown, Under::Field, |button, [row, at]| {
        let answer = Action::SendReplyKeyboardButton(rows[row][at].clone());
        on_click(button, answer, cx)
    });
    div()
        .id("reply-keyboard")
        .max_h(HIGHEST)
        .overflow_y_scroll()
        .bg(NightPalette::surface())
        .child(buttons)
}
