//! Small pills with a count or a sign.

use xilem::{
    Color, WidgetView,
    masonry::{
        layout::{Length, UnitPoint},
        properties::Padding,
    },
    style::Style as _,
    view::{ZStackExt, sized_box, zstack},
};

use super::{label::label, line::line};
use crate::tokens::{Control, Style, Theme};

/// The colors behind and of a count of unread messages: blue, gray when muted, inverted on
/// the open chat's row.
pub fn unread_colors(selected: bool, muted: bool, theme: Theme) -> (Color, Color) {
    let palette = theme.palette;
    if selected {
        let behind = if muted {
            palette.active_unread_muted
        } else {
            palette.accent_fg
        };
        (behind, palette.surface_selected)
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

/// Something at least this large.
fn room<State: 'static>(width: f64, height: f64) -> impl WidgetView<State> + use<State> {
    let least = |size: f64| Length::px(size.max(0.0));
    sized_box(label("")).dims((least(width), least(height)))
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
        radius: Some(style.radius.unwrap_or(theme.spacing.pill)),
        ..style
    };
    let padding = style.padding.unwrap_or([6.0, 1.0]);
    let around = 2.0 * (padding[0] + style.line(&theme.palette).0);
    let least = room(theme.spacing.badge_width - around, 0.0);
    let text = line(&text, theme.faces.badge, fg);
    let text = zstack((least, text)).alignment(UnitPoint::CENTER);
    look.frame(text, padding, &theme.palette)
}

/// How many chats of a folder are unread, on its tab filled with `tab`.
pub fn folder_badge<State: 'static>(
    text: String,
    (bg, tab): (Color, Color),
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    let sizes = theme.spacing;
    let color = theme.palette.accent_fg;
    let height = sizes.folder_badge_height;
    let count = if height > 0.0 {
        let least = room(height - 2.0 * sizes.folder_badge_x, 0.0);
        let text = zstack((least, line(&text, theme.faces.badge, color)));
        let text = text.alignment(UnitPoint::CENTER);
        let count = sized_box(text)
            .background_color(bg)
            .corner_radius(Length::px(height / 2.0))
            .padding(Padding::horizontal(Length::px(sizes.folder_badge_x)))
            .height(Length::px(height));
        count.boxed()
    } else {
        badge(text, (bg, color), theme).boxed()
    };
    let ring = sizes.folder_badge_ring;
    let count = sized_box(count)
        .background_color(if ring > 0.0 { tab } else { Color::TRANSPARENT })
        .corner_radius(Length::px(height / 2.0 + ring))
        .padding(Padding::all(Length::px(ring)));
    // Where there is more space than it needs, it is at the left of that
    let least = room(sizes.folder_badge_room + 2.0 * ring, 0.0);
    zstack((least, count.alignment(UnitPoint::TOP_LEFT)))
}
