//! Small labels: counts, dates.

use gpui::{Div, Rgba, SharedString, div, prelude::*, px};

use crate::tokens::{Lettered, NightPalette, Size, Typeface};

/// A count or a sign in a colored pill.
pub fn badge(text: impl Into<SharedString>, bg: Rgba, fg: Rgba) -> Div {
    div()
        .flex_shrink_0()
        .px(px(6.))
        .py(px(1.))
        .rounded(px(10.))
        .bg(bg)
        .face(Typeface::badge())
        .text_color(fg)
        .child(text.into())
}

/// How many messages are unread: blue, gray when muted, inverted on the open chat's row.
pub fn unread_badge(count: i32, selected: bool, muted: bool) -> Div {
    let (bg, fg) = if selected {
        (NightPalette::on_accent(), NightPalette::surface_selected())
    } else if muted {
        (NightPalette::badge_muted(), NightPalette::on_accent())
    } else {
        (NightPalette::badge_unread(), NightPalette::on_accent())
    };
    badge(count.to_string(), bg, fg)
}

/// A day between messages, or a notice over the chat's background.
pub fn date_pill(text: impl Into<SharedString>) -> Div {
    div()
        .px(px(12.))
        .py(px(3.))
        .rounded(px(12.))
        .bg(NightPalette::date_pill())
        .text_size(Size::small())
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(NightPalette::text_primary())
        .child(text.into())
}
