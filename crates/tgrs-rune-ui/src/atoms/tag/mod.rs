//! Small labels: counts, dates.

use rune::{Color, El, el};

use super::label::{strong, text};
use crate::tokens::{NightPalette as P, Size, Typeface};

/// A count or a sign in a colored pill.
pub fn badge(label: impl Into<String>, bg: Color, fg: Color) -> El {
    el().px(6.0)
        .py(1.0)
        .min_w(18.0)
        .center()
        .radius(9.0)
        .fill(bg)
        .child(text(label, Typeface::badge(), fg))
}

/// The colors behind and of a count of unread messages: blue, gray when muted, inverted on
/// the open chat's row.
pub fn unread_colors(selected: bool, muted: bool) -> (Color, Color) {
    if selected {
        (P::on_accent(), P::surface_selected())
    } else if muted {
        (P::badge_muted(), P::on_accent())
    } else {
        (P::badge_unread(), P::on_accent())
    }
}

/// A day between messages, or a notice over the chat's background.
pub fn date_pill(label: impl Into<String>) -> El {
    el().px(12.0)
        .py(3.0)
        .center()
        .radius(12.0)
        .fill(P::date_pill())
        .child(strong(label, Size::small(), P::text_primary()))
}
