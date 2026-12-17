//! Circular avatar atom and deterministic Telegram initials/tint helpers.

use gpui::{Div, FontWeight, Rgba, div, prelude::*, px, rgb};

use crate::tokens::NightPalette;

/// Computes up to two uppercase initials from a display name.
pub fn initials_of(name: &str) -> String {
    let out: String = name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .flat_map(char::to_uppercase)
        .collect();
    if out.is_empty() { "?".to_owned() } else { out }
}

/// Deterministic Telegram-style avatar & sender-name color from a numeric id.
pub fn avatar_color(id: i64) -> Rgba {
    const COLORS: [u32; 6] = [0xE17076, 0xEDA86C, 0xA695E7, 0x7BC862, 0x65AADD, 0xEE7AAE];
    let idx = (id.unsigned_abs() as usize) % COLORS.len();
    rgb(COLORS[idx])
}

/// Circular initials avatar with optional online presence dot.
pub fn avatar_circle(initials: String, bg: Rgba, size_px: f32, is_online: bool) -> Div {
    let mut circle = div()
        .relative()
        .w(px(size_px))
        .h(px(size_px))
        .flex_shrink_0()
        .rounded_full()
        .bg(bg)
        .flex()
        .items_center()
        .justify_center()
        .text_color(rgb(0xFFFFFF))
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(size_px * 0.36))
        .child(initials);
    if is_online {
        circle = circle.child(
            div()
                .absolute()
                .bottom(px(0.0))
                .right(px(0.0))
                .w(px(11.0))
                .h(px(11.0))
                .rounded_full()
                .bg(NightPalette::online())
                .border_2()
                .border_color(NightPalette::surface()),
        );
    }
    circle
}

#[cfg(test)]
mod tests;
