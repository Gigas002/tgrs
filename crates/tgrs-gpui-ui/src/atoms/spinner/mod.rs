//! Something is being waited for, and nobody knows how long.

use std::{f32::consts::PI, time::Duration};

use gpui::{
    AnyElement, Div, Rgba, Role, Svg, TimedTransformation, Transformation, div, prelude::*, px, svg,
};

use crate::tokens::{NightPalette as P, Size};

#[cfg(test)]
mod tests;

/// How much of the ring there is.
const LENGTH: f32 = 0.3;
/// How long a turn takes.
const PERIOD: Duration = Duration::from_secs(1);

/// A part of a ring, `size` wide, that turns; its line is `line` wide.
pub fn spinner(size: f32, line: f32, color: Rgba) -> Svg {
    svg()
        .data(ring(size, line).as_bytes())
        .size(px(size))
        .flex_shrink_0()
        .text_color(color)
        .with_timed_transformation(TimedTransformation::rotation(
            PERIOD,
            Transformation::default(),
        ))
}

fn ring(size: f32, line: f32) -> String {
    let (middle, radius) = (size / 2.0, (size - line) / 2.0);
    let round = 2.0 * PI * radius;
    let arc = round * LENGTH;
    format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {size} {size}'>\
         <circle cx='{middle}' cy='{middle}' r='{radius}' fill='none' stroke='#000' \
         stroke-width='{line}' stroke-linecap='round' stroke-dasharray='{arc:.3} {:.3}'/></svg>",
        round - arc
    )
}

/// A spinner on a disc, to put over a corner of the window; `text` beside it says what is
/// waited for.
pub fn waiting(text: Option<&'static str>) -> Div {
    /// Width of the disc.
    const DISC: f32 = 30.0;

    let turns = div()
        .size(px(DISC))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .child(spinner(20.0, 2.0, P::placeholder()));
    let text = text.map(|text| {
        div()
            .pl(px(4.0))
            .pr(px(14.0))
            .whitespace_nowrap()
            .text_size(Size::body())
            .text_color(P::text_secondary())
            .child(text)
    });
    div()
        .h(px(DISC))
        .flex()
        .items_center()
        .rounded_full()
        .bg(P::surface())
        .border_1()
        .border_color(P::border())
        .child(turns)
        .children(text)
}

/// `inner`, which is `size` wide, with a spinner around it.
pub fn spinner_around(inner: Option<AnyElement>, size: f32, color: Rgba) -> Div {
    /// Width of the line.
    const LINE: f32 = 3.0;
    /// From what is inside to the line.
    const GAP: f32 = 1.5;

    let outer = size + 2.0 * (GAP + LINE);
    let turns = div().absolute().top_0().left_0();
    div()
        .relative()
        .size(px(outer))
        .flex()
        .items_center()
        .justify_center()
        .children(inner)
        .child(
            turns
                .id("waits")
                .role(Role::ProgressIndicator)
                .child(spinner(outer, LINE, color)),
        )
}
