//! Something is being waited for, and nobody knows how long; or how much of it is there.

mod breathing;
mod ring;

use xilem::{
    AnyWidgetView, Color, WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::{Padding, types::CrossAxisAlignment},
    },
    style::Style,
    view::{flex_row, sized_box, zstack},
};

use self::ring::{Look, Turning, ring};
use super::label::label;
use crate::tokens::{Motion, Theme};

/// A part of a ring, `size` wide, that turns; its line is `line` wide.
pub fn spinner<State: 'static>(
    size: f64,
    line: f64,
    color: Color,
    motion: Motion,
) -> impl WidgetView<State> + use<State> {
    ring(Look {
        size,
        radius: (size - line) / 2.0,
        line,
        color,
        turning: if motion.breathing_spinner && !motion.still {
            Turning::Breathing
        } else {
            Turning::Steady
        },
        still: motion.still,
    })
}

/// As much of a ring as is there of something that is loaded, a `part` from 0 to 1, to put on a
/// circle that is `size` wide; its line is `line` wide and as far from the edge as half of that.
/// It turns, slower than a [`spinner`], and grows by and by when there is more.
pub fn loaded<State: 'static>(
    size: f64,
    line: f64,
    part: f32,
    color: Color,
    motion: Motion,
) -> impl WidgetView<State> + use<State> {
    ring(Look {
        size,
        radius: size / 2.0 - line,
        line,
        color,
        turning: Turning::Loaded(part),
        still: motion.still,
    })
}

/// A spinner on a disc, to put over a corner of the window; `text` beside it says what is
/// waited for.
pub fn waiting<State: 'static>(
    text: Option<&'static str>,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    /// Width of the disc.
    const DISC: f64 = 30.0;

    let turns = zstack((spinner(20.0, 2.0, theme.palette.placeholder, theme.motion),));
    let disc = Length::px(DISC - 2.0);
    let text = text.map(|text| {
        let text = label(text).text_size(theme.typography.body);
        let text = text.color(theme.palette.text_secondary);
        sized_box(text).padding(Padding {
            left: Length::px(4.0),
            right: Length::px(14.0),
            ..Padding::ZERO
        })
    });
    let line = flex_row((turns.dims((disc, disc)), text))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::ZERO);
    sized_box(line)
        .dims((Dim::MaxContent, Length::px(DISC)))
        .background_color(theme.palette.surface)
        .border(theme.palette.border, Length::px(1.0))
        .corner_radius(Length::px(DISC / 2.0))
}

/// `inner`, which is `size` wide, with a spinner around it.
pub fn spinner_around<State: 'static>(
    inner: Option<Box<AnyWidgetView<State>>>,
    size: f64,
    color: Color,
    motion: Motion,
) -> impl WidgetView<State> + use<State> {
    /// Width of the line.
    const LINE: f64 = 3.0;
    /// From what is inside to the line.
    const GAP: f64 = 1.5;

    let outer = size + 2.0 * (GAP + LINE);
    zstack((inner, spinner(outer, LINE, color, motion)))
        .dims((Length::px(outer), Length::px(outer)))
}
