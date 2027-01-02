//! A round button over the corner of the messages, with how many are unread on its edge.

use xilem::{
    AnyWidgetView, Color, WidgetView,
    masonry::layout::{Length, UnitPoint},
    style::Style,
    view::{ZStackExt, sized_box, transformed, zstack},
};

use crate::{
    atoms::{
        badge::{badge, unread_colors},
        line::line,
        pointed::pointed,
        push_button::button,
    },
    classes::ClassExt,
    icons::svg_icon,
    tokens::{Face, Theme, sides},
};

/// What is on a button over the messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CornerFace {
    /// These letters.
    Sign(&'static str),
    /// The SVG there.
    Icon(&'static str),
}

/// A button over the messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CornerButton {
    /// What is on it.
    pub face: CornerFace,
    /// That is in the accent color.
    pub accent: bool,
    /// How many are unread; not shown if 0.
    pub count: i32,
    /// That is at the middle of its top, and not in its corner.
    pub count_on_top: bool,
}

/// How far a count in the corner of a button stands out at its right.
const BESIDE: f64 = 3.0;
/// At the sides of a count over a button.
const COUNT_X: f64 = 5.0;

/// The button that `look` tells of.
pub fn corner_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    look: CornerButton,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let (palette, sizes) = (theme.palette, theme.spacing);
    let whole = || {
        (
            Length::px(sizes.corner_button),
            Length::px(sizes.corner_button),
        )
    };
    let face = |color| -> Box<AnyWidgetView<State>> {
        match look.face {
            CornerFace::Sign(sign) => {
                line(sign, Face::new(None, theme.typography.body, true), color).boxed()
            }
            CornerFace::Icon(path) => svg_icon(path, color, sizes.corner_icon).boxed(),
        }
    };
    let color = if look.accent {
        palette.accent_text
    } else {
        palette.corner_icon
    };
    let hovered = if palette.icon_hover.components[3] == 0.0 {
        color
    } else {
        palette.icon_hover
    };
    // Pressed as well where the count is over it
    let on_it = |color| {
        let count = (look.count > 0).then(|| {
            let (count, at) = count_of(look, theme);
            count.alignment(at)
        });
        zstack((face(color), count)).dims(whole()).boxed()
    };
    let room = button(sized_box(face(Color::TRANSPARENT)), on_click)
        .with_class("to-down")
        .dims(whole());
    pointed(room, [on_it(color), on_it(hovered)])
}

/// How many are unread, and where on the edge of the button that `look` tells of that is.
fn count_of<State: 'static>(
    look: CornerButton,
    theme: Theme,
) -> (impl WidgetView<State>, UnitPoint) {
    let sizes = theme.spacing;
    let colors = unread_colors(false, false, theme);
    let count = look.count.to_string();
    let up = sizes.corner_count_up;
    let (count, place, at) = if look.count_on_top {
        let (behind, of) = colors;
        let face = Face::new(None, sizes.corner_count_text as f32, true);
        let room = (sizes.corner_count - 2.0 * COUNT_X).max(0.0);
        let room = (Length::px(room), Length::px(sizes.corner_count));
        let least = sized_box(line("", face, of)).dims(room);
        let text = zstack((least, line(&count, face, of))).alignment(UnitPoint::CENTER);
        let count = sized_box(text)
            .padding(sides([COUNT_X, 0.0]))
            .background_color(behind)
            .corner_radius(Length::px(sizes.corner_count / 2.0));
        (count.boxed(), (0.0, -up), UnitPoint::TOP)
    } else {
        let count = badge(count, colors, theme).boxed();
        (count, (BESIDE, -up), UnitPoint::TOP_RIGHT)
    };
    (transformed(count).translate(place), at)
}
