//! The screens, each drawing one view model of the session.

mod auth;
mod buttons;
mod chat;
mod composer;
mod context_menu;
mod main_menu;
mod overlays;
mod sidebar;

use rune::{El, col, row};
use tgrs_app::{session::view_model::ReadMark, theme::panels::Side};
use tgrs_rune_ui::{
    atoms::message_time::Marks,
    tokens::{NightPalette as P, Size},
};

/// The check marks of a message.
fn marks(read: ReadMark) -> Option<Marks<'static>> {
    read.icon().map(|icon| Marks {
        path: icon.path(),
        two: read == ReadMark::Read,
    })
}

/// `panel` with a line at its edge to the rest of the window, of which it is at `side`.
fn edged(panel: El, side: Side) -> El {
    let widths = match side {
        Side::Left => [0.0, 1.0, 0.0, 0.0],
        Side::Right => [0.0, 0.0, 0.0, 1.0],
        Side::Top => [0.0, 0.0, 1.0, 0.0],
        Side::Bottom => [1.0, 0.0, 0.0, 0.0],
    };
    panel.fill(P::surface()).border_sides(widths, P::border())
}

/// A panel `size` wide at the left or right `side` of the window.
fn beside(size: f32, side: Side) -> El {
    let panel = col().w(size).h_full().shrink_by(0.0);
    if Size::splitter() > 0.0 {
        edged(panel, side)
    } else {
        // The window draws the lines
        panel.fill(P::surface())
    }
}

/// A bar `size` high at the top or bottom `side` of what it is on.
pub(crate) fn across(size: f32, side: Side) -> El {
    edged(row().w_full().h(size).shrink_by(0.0).items_center(), side)
}
