//! The screens of `tgrs-gpui`, each drawing one of the session's view models.

pub mod auth;
mod buttons;
pub mod chat;
pub mod composer;
pub mod context_menu;
pub mod overlays;
pub mod sidebar;

use gpui::{Div, div, prelude::*, px};
use tgrs_app::{session::view_model::ReadMark, theme::panels::Side};
use tgrs_gpui_ui::{
    atoms::message_time::Marks,
    tokens::{NightPalette, Size},
};

/// The check marks of a message.
fn marks(read: ReadMark) -> Option<Marks> {
    read.icon().map(|icon| Marks {
        path: icon.path(),
        two: read == ReadMark::Read,
    })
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

/// A bar `size` high at the top or bottom `side` of the chat.
pub(crate) fn across(size: f32, side: Side) -> Div {
    let bar = div().h(px(size)).flex_shrink_0().flex().items_center();
    edged(bar, side).bg(NightPalette::surface())
}
