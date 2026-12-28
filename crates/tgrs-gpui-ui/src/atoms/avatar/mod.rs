//! Circular avatar atom.

use gpui::{Div, FontWeight, Pixels, Rgba, div, prelude::*, px};

use crate::tokens::NightPalette;

/// Circular initials avatar with optional online presence dot.
pub fn avatar_circle(initials: String, bg: Rgba, size: Pixels, is_online: bool) -> Div {
    let mut circle = div()
        .relative()
        .size(size)
        .flex_shrink_0()
        .rounded_full()
        .bg(bg)
        .flex()
        .items_center()
        .justify_center()
        .text_color(NightPalette::on_accent())
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(size * 0.36)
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
