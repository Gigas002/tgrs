//! Small labels: counts, dates.

use gpui::{Div, Rgba, SharedString, div, prelude::*, px};

use crate::tokens::{Control, Face, Lettered, NightPalette as P, Outlined, Size, Typeface};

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
    let face = Face::from(Size::service_text()).bold();
    div()
        .px(Size::service_x())
        .pt(Size::service_top())
        .pb(Size::service_bottom())
        .rounded(Size::pill())
        .bg(P::date_pill())
        .face(face)
        .text_color(P::service_color())
        .child(text.into())
}

/// The line over new messages, from side to side.
pub fn unread_bar(text: impl Into<SharedString>) -> Div {
    let face = Face::from(Size::unread_bar_text()).bold();
    div()
        .w_full()
        .py(Size::unread_bar_y())
        .flex()
        .justify_center()
        .bg(P::unread_bar_bg())
        .face(face)
        .text_color(P::unread_bar_color())
        .child(text.into())
}
