//! Reusable drawer/panel header molecule with title and optional subtitle.

use gpui::{Div, FontWeight, div, prelude::*, px};

use crate::tokens::{NightPalette, Typography};

/// Header bar layout for side drawers and modals.
pub fn drawer_header(title: String, subtitle: Option<String>) -> Div {
    let mut left = div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .flex_1()
        .min_w_0()
        .child(
            div()
                .text_size(px(Typography::HEADING))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(NightPalette::text_primary())
                .child(title),
        );
    if let Some(sub) = subtitle {
        left = left.child(
            div()
                .text_size(px(Typography::SMALL))
                .text_color(NightPalette::text_secondary())
                .child(sub),
        );
    }
    div()
        .w_full()
        .px(px(14.0))
        .py(px(10.0))
        .bg(NightPalette::surface())
        .border_b_1()
        .border_color(NightPalette::border())
        .flex()
        .items_center()
        .justify_between()
        .child(left)
}
