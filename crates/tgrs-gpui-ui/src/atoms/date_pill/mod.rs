//! Centered subtle date/system pill atom inside the chat canvas.

use gpui::{Div, FontWeight, div, prelude::*, px};

use crate::tokens::{NightPalette, Typography};

/// Centered subtle date/system pill (`Today`, `Dec 15`).
pub fn date_pill(label: String) -> Div {
    div().w_full().flex().justify_center().py(px(6.0)).child(
        div()
            .px(px(12.0))
            .py(px(3.0))
            .rounded(px(12.0))
            .bg(NightPalette::date_pill())
            .text_color(NightPalette::text_primary())
            .text_size(px(Typography::MICRO))
            .font_weight(FontWeight::MEDIUM)
            .child(label),
    )
}
