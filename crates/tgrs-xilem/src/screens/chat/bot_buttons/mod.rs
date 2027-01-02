//! The buttons of bots, in rows from side to side: `[chat] bot_buttons = "wide"`.

use tgrs_app::session::{
    Action,
    view_model::message::{MessageVm, button_mark},
};
use tgrs_assets::Icon;
use tgrs_xilem_ui::{
    arrange::{Item, Place, column},
    atoms::scrolled::scrolled,
    molecules::{
        bot_buttons::{BotButton, Under, bot_buttons},
        bubble::Bubble,
    },
    tokens::Theme,
};
use xilem::{WidgetView, masonry::layout::Dim, style::Style, view::sized_box};

use super::{Any, act};
use crate::state::AppState;

#[cfg(test)]
mod tests;

/// The highest the answers get; more of them are scrolled.
const HIGHEST: f64 = 194.0;

/// `bubble` of `m` with this `look` and the buttons that a bot put under it, and how high those
/// are.
pub(super) fn under_message(
    bubble: impl WidgetView<AppState>,
    m: &MessageVm,
    look: &Bubble,
    theme: Theme,
) -> (Any, f64) {
    let rows = m.inline_keyboard.iter().map(|buttons| {
        let shown = buttons.iter().map(|button| BotButton {
            label: &button.text,
            icon: button_mark(&button.action).map(Icon::path),
        });
        shown.collect()
    });
    let rows: Vec<Vec<_>> = rows.collect();
    let under = Under::Message(look.corners_of_buttons(&theme));
    let buttons = bot_buttons(&rows, under, theme, &|[row, at]| {
        act(Action::PressInlineButton {
            message_id: m.id,
            action: m.inline_keyboard[row][at].action.clone(),
        })
    });
    let parts = vec![
        Item::new(Place::Whole, bubble),
        Item::new(Place::Whole, buttons),
    ];
    let gap = theme.spacing.bot_button_gap;
    let high = rows.len() as f64 * (theme.spacing.bot_button_height + gap);
    let shown = column(gap, parts).at_most(look.max_width);
    (shown.boxed(), high)
}

/// The answers that a bot offers.
pub(super) fn answers(rows: &[Vec<String>], theme: Theme) -> Any {
    let shown = rows.iter().map(|labels| {
        let shown = labels.iter().map(|label| BotButton { label, icon: None });
        shown.collect()
    });
    let shown: Vec<Vec<_>> = shown.collect();
    let buttons = bot_buttons(&shown, Under::Field, theme, &|[row, at]| {
        act(Action::SendReplyKeyboardButton(rows[row][at].clone()))
    });
    let buttons = Item::new(Place::Whole, scrolled(buttons)).at_most(HIGHEST);
    sized_box(column(0.0, vec![buttons]))
        .background_color(theme.palette.surface)
        .width(Dim::Stretch)
        .boxed()
}
