//! Small labels: counts, dates.

use gpui::{Div, Rgba, SharedString, div, prelude::*, px};

use crate::tokens::{Control, Lettered, NightPalette as P, Outlined, Size, Typeface};

/// A count or a sign in a colored pill.
pub fn badge(text: impl Into<SharedString>, (bg, fg): (Rgba, Rgba)) -> Div {
    let style = Control::Badge.style();
    let [x, y] = style.padding.unwrap_or([px(6.0), px(1.0)]);
    div()
        .flex_shrink_0()
        .flex()
        .justify_center()
        .min_w(Size::badge_width())
        .px(x)
        .py(y)
        .rounded(style.radius.unwrap_or_else(Size::pill))
        .outlined(&style)
        .bg(bg)
        .face(Typeface::badge())
        .text_color(fg)
        .child(text.into())
}

/// The colors behind and of a count of unread messages: blue, gray when muted, inverted on
/// the open chat's row.
pub fn unread_colors(selected: bool, muted: bool) -> (Rgba, Rgba) {
    if selected {
        let behind = if muted {
            P::active_unread_muted
        } else {
            P::on_accent
        };
        (behind(), P::surface_selected())
    } else if muted {
        (P::badge_muted(), P::on_accent())
    } else {
        let style = Control::Badge.style();
        (
            style.background.unwrap_or_else(P::badge_unread),
            style.foreground.unwrap_or_else(P::on_accent),
        )
    }
}

/// How many messages are unread, in the [`unread_colors`].
pub fn unread_badge(count: i32, selected: bool, muted: bool) -> Div {
    badge(count.to_string(), unread_colors(selected, muted))
}

/// A day between messages, or a notice over the chat's background.
pub fn date_pill(text: impl Into<SharedString>) -> Div {
    div()
        .px(px(12.))
        .py(px(3.))
        .rounded(Size::pill())
        .bg(P::date_pill())
        .text_size(Size::small())
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(P::text_primary())
        .child(text.into())
}
