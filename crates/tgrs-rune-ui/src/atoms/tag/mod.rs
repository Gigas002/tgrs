//! Small labels: counts, dates.

use rune::{Color, El, el};

use super::label::{strong, text};
use crate::tokens::{Control, NightPalette as P, Size, Typeface};

/// A count or a sign in a colored pill.
pub fn badge(label: impl Into<String>, bg: Color, fg: Color) -> El {
    let badge = el()
        .px(6.0)
        .py(1.0)
        .min_w(Size::badge_width())
        .center()
        .radius(Size::pill());
    let shape = Control::Badge.style().shape();
    shape
        .on(badge)
        .fill(bg)
        .child(text(label, Typeface::badge(), fg))
}

/// The colors behind and of a count of unread messages: blue, gray when muted, inverted on
/// the open chat's row.
pub fn unread_colors(selected: bool, muted: bool) -> (Color, Color) {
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

/// A day between messages, or a notice over the chat's background.
pub fn date_pill(label: impl Into<String>) -> El {
    el().px(Size::service_x())
        .pt(Size::service_top())
        .pb(Size::service_bottom())
        .center()
        .radius(Size::pill())
        .fill(P::date_pill())
        .child(strong(label, Size::service_text(), P::service_color()))
}

/// The line over new messages, from side to side.
pub fn unread_bar(label: impl Into<String>) -> El {
    let label = strong(label, Size::unread_bar_text(), P::unread_bar_color());
    el().w_full()
        .py(Size::unread_bar_y())
        .center()
        .fill(P::unread_bar_bg())
        .child(label)
}
