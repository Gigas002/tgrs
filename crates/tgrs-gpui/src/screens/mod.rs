//! The screens of `tgrs-gpui`, each drawing one of the session's view models.

pub mod auth;
#[cfg(feature = "bot-keyboards")]
mod bot_buttons;
mod buttons;
pub mod chat;
pub mod composer;
pub mod context_menu;
pub mod main_menu;
pub mod overlays;
pub(crate) mod question;
pub mod sidebar;
pub(crate) mod window;

use gpui::{Context, Div, MouseButton, Stateful, div, prelude::*, px};
use tgrs_app::{
    session::{Action, view_model::ReadMark},
    theme::panels::Side,
};
use tgrs_gpui_ui::{
    atoms::message_time::Marks,
    tokens::{NightPalette, Size},
};

use crate::app::TelegramApp;

/// The check marks of a message.
fn marks(read: ReadMark) -> Option<Marks> {
    read.icon().map(|icon| Marks {
        path: icon.path(),
        two: read == ReadMark::Read,
    })
}

/// `element`, which does `action` when it is clicked.
fn on_click(element: Stateful<Div>, action: Action, cx: &Context<TelegramApp>) -> Stateful<Div> {
    element.on_click(cx.listener(move |this, _, _, cx| this.dispatch(action.clone(), cx)))
}

/// `part` of a message, which does `action` when it is clicked; the message itself doesn't
/// hear the press then.
fn on_part_click(part: Stateful<Div>, action: Action, cx: &Context<TelegramApp>) -> Stateful<Div> {
    on_click(keeps_press(part), action, cx)
}

/// `part` of a message, a press on which the message itself doesn't hear.
fn keeps_press<E: InteractiveElement>(part: E) -> E {
    part.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

/// `panel` with a line at its edge to the rest of the window, of which it is at `side`.
fn edged(panel: Div, side: Side) -> Div {
    let panel = panel.border_color(NightPalette::border());
    match side {
        Side::Left => panel.border_r_1(),
        Side::Right => panel.border_l_1(),
        Side::Top => panel.border_b_1(),
        Side::Bottom => panel.border_t_1(),
    }
}

/// A panel `size` wide at the left or right `side` of the window.
fn beside(size: f32, side: Side) -> Div {
    let panel = div().w(px(size)).flex_shrink_0().h_full();
    let panel = panel.bg(NightPalette::surface());
    if Size::splitter() > px(0.0) {
        edged(panel, side)
    } else {
        // The window draws the lines
        panel
    }
}

/// A bar of a chat at the top or bottom `side` of it, with a line at its edge unless
/// [`outer_line`] is there.
fn chat_bar(bar: Div, side: Side) -> Div {
    let bar = bar.bg(NightPalette::surface());
    if Size::edge_out() > px(0.0) {
        bar
    } else {
        edged(bar, side)
    }
}

/// The line of the bar beyond the top or the bottom `side` of what this is for, where the theme
/// has it out of the bar.
fn outer_line(side: Side) -> Option<Div> {
    let line = div().absolute().left_0().right_0().h(Size::edge_out());
    let line = line.bg(NightPalette::border());
    let line = match side {
        Side::Top => line.top_0(),
        _ => line.bottom_0(),
    };
    (Size::edge_out() > px(0.0)).then_some(line)
}

/// A bar `size` high at the top or bottom `side` of what it is on.
pub(crate) fn across(size: f32, side: Side) -> Div {
    edged(bar(size), side).bg(NightPalette::surface())
}

fn bar(size: f32) -> Div {
    let bar = div().w_full().h(px(size)).flex_shrink_0();
    bar.flex().items_center()
}
