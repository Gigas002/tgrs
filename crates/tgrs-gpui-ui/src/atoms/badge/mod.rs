//! Pill and unread counter badge atoms.

use gpui::{Div, FontWeight, Rgba, div, prelude::*, px};

use crate::tokens::NightPalette;

/// Generic pill badge with custom background and foreground colors.
pub fn pill_badge(text: String, bg: Rgba, fg: Rgba) -> Div {
    div()
        .px(px(7.0))
        .py(px(2.0))
        .rounded(px(10.0))
        .bg(bg)
        .text_color(fg)
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

/// Telegram-style unread counter badge (blue, muted gray, or inverted on selected row).
pub fn unread_badge(count: i32, is_muted: bool, is_selected: bool) -> Div {
    let (bg, fg) = if is_selected {
        (NightPalette::on_accent(), NightPalette::surface_selected())
    } else if is_muted {
        (NightPalette::badge_muted(), NightPalette::on_accent())
    } else {
        (NightPalette::badge_unread(), NightPalette::on_accent())
    };
    pill_badge(count.to_string(), bg, fg)
}
