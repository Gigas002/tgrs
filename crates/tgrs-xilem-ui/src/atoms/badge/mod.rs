//! Small pill badge atom (unread counter or reaction pill).

use crate::atoms::label::lettered;
use xilem::{Color, WidgetView, style::Style as _};

use crate::tokens::{Control, Style, Theme};

/// The colors behind and of a count of unread messages: blue, gray when muted, inverted on
/// the open chat's row.
pub fn unread_colors(selected: bool, muted: bool, theme: Theme) -> (Color, Color) {
    let palette = theme.palette;
    if selected {
        (palette.accent_fg, palette.surface_selected)
    } else if muted {
        (palette.badge_muted, palette.accent_fg)
    } else {
        let style = theme.controls.get(Control::Badge);
        (
            style.background.unwrap_or(palette.badge_unread),
            style.foreground.unwrap_or(palette.accent_fg),
        )
    }
}

/// A count or a sign in a colored pill.
pub fn badge<State: 'static>(
    text: String,
    (bg, fg): (Color, Color),
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    let style = theme.controls.get(Control::Badge);
    let look = Style {
        background: Some(bg),
        radius: style.radius.or(Some(10.0)),
        ..style
    };
    let text = lettered(text, theme.faces.badge).color(fg);
    look.frame(text, [7.0, 2.0], &theme.palette)
}
