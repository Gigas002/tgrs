//! Flat clickable row molecule for menus, drawers, and lists.

use gpui::{Div, div, prelude::*, px};

use crate::tokens::{NightPalette, Typography};

/// Flat Telegram Desktop-style row with primary label and optional muted subtitle.
pub fn action_row(primary: String, secondary: Option<String>, danger: bool) -> Div {
    let fg = if danger {
        NightPalette::danger()
    } else {
        NightPalette::text_primary()
    };
    let mut col = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .px(px(12.0))
        .py(px(9.0))
        .rounded(px(8.0))
        .hover(|s| s.bg(NightPalette::surface_hover()))
        .cursor_pointer()
        .child(
            div()
                .text_size(px(Typography::BODY))
                .text_color(fg)
                .child(primary),
        );
    if let Some(sub) = secondary {
        col = col.child(
            div()
                .text_size(px(Typography::SMALL))
                .text_color(NightPalette::text_secondary())
                .child(sub),
        );
    }
    col
}
