//! The screens of `tgrs-gpui`, each drawing one of the session's view models.

pub mod auth;
pub mod chat;
pub mod composer;
pub mod context_menu;
pub mod overlays;
pub mod sidebar;

use gpui::{Div, SharedString, div, prelude::*, px};
use tgrs_gpui_ui::tokens::NightPalette;

/// A day pill or the empty-chat notice.
pub(crate) fn pill(text: impl Into<SharedString>) -> Div {
    div()
        .px(px(12.))
        .py(px(3.))
        .rounded(px(12.))
        .bg(NightPalette::date_pill())
        .text_xs()
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(NightPalette::text_primary())
        .child(text.into())
}
