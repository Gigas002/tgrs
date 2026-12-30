//! Something is being waited for, and nobody knows how long.

use std::{f32::consts::PI, time::Duration};

use gpui::{
    AnyElement, Div, Rgba, Role, Svg, TimedTransformation, Transformation, div, prelude::*, px, svg,
};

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
