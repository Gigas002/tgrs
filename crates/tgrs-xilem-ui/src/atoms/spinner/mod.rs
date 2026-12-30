//! Something is being waited for, and nobody knows how long.

use xilem::{
    AnyWidgetView, Color, WidgetView,
    masonry::{
        layout::Length,
        properties::{AnimationDuration, TrackColor, TrackThickness},
    },
    style::Style,
    view::{self, zstack},
};

/// A part of a ring, `size` wide, that turns; its line is `line` wide.
pub fn spinner<State: 'static>(
    size: f64,
    line: f64,
    color: Color,
) -> impl WidgetView<State> + use<State> {
    view::spinner()
        .prop(TrackColor {
            active: color,
            inactive: Color::TRANSPARENT,
        })
        .prop(TrackThickness(Length::px(line)))
        .prop(AnimationDuration { seconds: 1.0 })
        .dims((Length::px(size), Length::px(size)))
}

/// `inner`, which is `size` wide, with a spinner around it.
pub fn spinner_around<State: 'static>(
    inner: Option<Box<AnyWidgetView<State>>>,
    size: f64,
    color: Color,
) -> impl WidgetView<State> + use<State> {
    /// Width of the line.
    const LINE: f64 = 3.0;
    /// From what is inside to the line.
    const GAP: f64 = 1.5;

    let outer = size + 2.0 * (GAP + LINE);
    zstack((inner, spinner(outer, LINE, color))).dims((Length::px(outer), Length::px(outer)))
}
