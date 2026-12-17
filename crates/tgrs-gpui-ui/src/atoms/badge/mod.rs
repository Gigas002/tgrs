//! Pill and unread counter badge atoms.

use gpui::{Div, FontWeight, Rgba, div, prelude::*, px, rgb};

use crate::tokens::{NightPalette, Typography};

/// Generic pill badge with custom background and foreground colors.
pub fn pill_badge(text: String, bg: Rgba, fg: Rgba) -> Div {
    div()
        .px(px(7.0))
        .py(px(2.0))
        .rounded(px(10.0))
        .bg(bg)
        .text_color(fg)
        .text_size(px(Typography::MICRO))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

/// Telegram-style unread counter badge (blue, muted gray, or inverted on selected row).
pub fn unread_badge(count: i32, is_muted: bool, is_selected: bool) -> Div {
    let (bg, fg) = if is_selected {
        (rgb(0xFFFFFF), NightPalette::surface_selected())
    } else if is_muted {
        (NightPalette::badge_muted(), rgb(0xFFFFFF))
    } else {
        (NightPalette::badge_unread(), rgb(0xFFFFFF))
    };
    pill_badge(count.to_string(), bg, fg)
}
