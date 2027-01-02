//! The ring of Telegram Desktop (`InfiniteRadialAnimation`), which grows at its front and then
//! shrinks at its end while it turns once a second.

use std::{
    f64::consts::{PI, TAU},
    time::Duration,
};

use gpui::{
    Animation, AnimationExt, IntoElement, LineCap, PathBuilder, PathStyle, Pixels, Rgba,
    StrokeOptions, canvas, div, point, prelude::*, px,
};

#[cfg(test)]
mod tests;

/// Seconds it takes to grow and to shrink again.
const BREATH: f64 = 3.0;
/// How much of the ring there is at least and at most.
const ARCS: [f64; 2] = [0.0625, 0.75];
/// Seconds after which it is as at first: 16 breaths, each 11/16 of a turn ahead of the last.
const PERIOD: f64 = 16.0 * BREATH;

/// Where it begins after so many `seconds`, and how much of the ring there is, both in turns.
fn arc(seconds: f64) -> [f64; 2] {
    /// When it begins to grow and to shrink, and how long that takes, as parts of a breath.
    const GROWS: f64 = 1.0 / 6.0;
    const SHRINKS: f64 = 2.0 / 3.0;
    const TAKES: f64 = 1.0 / 3.0;

    let [least, most] = ARCS;
    let (breaths, part) = ((seconds / BREATH).floor(), (seconds / BREATH).fract());
    // Half a wave of a sine
    let done = |from: f64| (1.0 - (PI * ((part - from) / TAKES).clamp(0.0, 1.0)).cos()) / 2.0;
    let (grown, shrunk) = (done(GROWS), done(SHRINKS));
    let ahead = (breaths + shrunk) * (most - least);
    [
        (seconds + ahead).fract(),
        least + (grown - shrunk) * (most - least),
    ]
}

/// It, `size` wide, with a line this wide.
pub fn breathing(size: f32, line: f32, color: Rgba) -> impl IntoElement {
    let animation = Animation::new(Duration::from_secs_f64(PERIOD)).repeat();
    let room = div().size(px(size)).flex_none();
    room.with_animation("breathes", animation, move |room, part| {
        let arc = arc(f64::from(part) * PERIOD);
        room.child(drawn(size, line, arc, color))
    })
}

/// A part of a ring.
fn drawn(size: f32, line: f32, [start, length]: [f64; 2], color: Rgba) -> impl IntoElement {
    let paint = move |bounds: gpui::Bounds<Pixels>, (), window: &mut gpui::Window, _: &mut _| {
        let radius = px((size - line) / 2.0);
        let at = |turn: f64| {
            let (sin, cos) = (turn * TAU).sin_cos();
            bounds.center() + point(radius * cos as f32, radius * sin as f32)
        };
        let mut path = PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
            line_width: line,
            line_cap: LineCap::Round,
            ..StrokeOptions::default()
        }));
        path.move_to(at(start));
        let is_large = length > 0.5;
        path.arc_to(
            point(radius, radius),
            px(0.0),
            is_large,
            true,
            at(start + length),
        );
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    };
    canvas(|_, _, _| (), paint).size_full()
}
