//! A switch, for something that is on or off.

use xilem::{
    Color, WidgetView,
    masonry::layout::{Length, UnitPoint},
    style::Style,
    view::{ZStackExt, sized_box, transformed, zstack},
};

use super::label::label;
use crate::tokens::Theme;

/// Its size.
const SIZE: (f64, f64) = (34.0, 20.0);
/// The size of what the knob moves on.
const TRACK: (f64, f64) = (28.0, 14.0);
/// Width of the knob.
const KNOB: f64 = 18.0;

/// A round box as large as that, with a line in `color` around it.
fn pill<State: 'static>(
    (width, height): (f64, f64),
    fill: Color,
    (line, color): (f64, Color),
) -> impl WidgetView<State> + use<State> {
    sized_box(label(""))
        .dims((Length::px(width), Length::px(height)))
        .background_color(fill)
        .border(color, Length::px(line))
        .corner_radius(Length::px(height / 2.0))
}

/// A switch as it is while what it stands for is `on`; it is the row it is in that is
/// pressed. Its measures are those of Telegram Desktop's `defaultToggle`.
pub fn switch<State: 'static>(on: bool, theme: Theme) -> impl WidgetView<State> + use<State> {
    let palette = theme.palette;
    let color = if on {
        palette.option_on
    } else {
        palette.option_off
    };
    let right = if on { TRACK.0 - TRACK.1 } else { 0.0 };
    let track = pill(TRACK, color, (0.0, color));
    let knob = pill((KNOB, KNOB), palette.surface, (2.0, color));
    let knob = transformed(knob).translate((1.0 + right, 0.0));
    zstack((track, knob.alignment(UnitPoint::LEFT))).dims((Length::px(SIZE.0), Length::px(SIZE.1)))
}
