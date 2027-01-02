//! Something is being waited for, and nobody knows how long; or how much of it is there.

use std::{
    f32::consts::PI,
    time::{Duration, Instant},
};

use gpui::{
    AnyElement, App, Div, Pixels, Rgba, Role, Svg, TimedTransformation, Transformation, Window,
    div, prelude::*, px, svg,
};

use self::{breathing::breathing, growth::Growth};
use crate::tokens::{Motion, NightPalette as P, Size};

mod breathing;
mod growth;

#[cfg(test)]
mod tests;

/// How much of the ring there is.
const LENGTH: f32 = 0.3;
/// How long a turn takes.
const PERIOD: Duration = Duration::from_secs(1);

/// How long a turn of a [`loaded`] ring takes.
const LOADED_PERIOD: Duration = Duration::from_secs(3);

/// A part of a ring, `size` wide, that turns; its line is `line` wide.
pub fn spinner(size: f32, line: f32, color: Rgba) -> AnyElement {
    if Motion::get().breathing_spinner {
        return breathing(size, line, color).into_any_element();
    }
    let ring = turning(ring(size, line, LENGTH), size, PERIOD);
    ring.text_color(color).into_any_element()
}

/// As much of a ring as is there of something that is loaded, a `part` from 0 to 1, to put on a
/// circle that is `size` wide; its line is `line` wide and as far from the edge as half of that.
/// It turns, slower than a [`spinner`], and grows by and by when there is more. There is one of it
/// in an element with an id.
pub fn loaded(size: f32, line: f32, part: f32, color: Rgba) -> Loaded {
    Loaded {
        size: size - line,
        line,
        part,
        color,
        edge: px(line / 2.0),
    }
}

/// What [`loaded`] gives.
#[derive(IntoElement)]
pub struct Loaded {
    size: f32,
    line: f32,
    part: f32,
    color: Rgba,
    edge: Pixels,
}

impl Loaded {
    /// It is so far from the left and the top of the circle.
    pub fn at(mut self, edge: Pixels) -> Self {
        self.edge = edge;
        self
    }
}

impl RenderOnce for Loaded {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (now, part, still) = (Instant::now(), self.part, cx.reduce_motion());
        let growth = window.use_keyed_state("loaded", cx, |_, _| Growth::new(part, now));
        // Nobody has to be told: it is drawn right now
        let mut growth = growth.as_mut(cx);
        growth.follow(part, now);
        let shown = if still { part } else { growth.shown(now) };
        if !still && growth.is_growing(now) {
            window.request_animation_frame();
        }
        let ring = ring(self.size, self.line, length(shown));
        let ring = turning(ring, self.size, LOADED_PERIOD);
        ring.text_color(self.color)
            .absolute()
            .left(self.edge)
            .top(self.edge)
    }
}

/// How much of a [`loaded`] ring there is for a `part` from 0 to 1: something for nothing, too, as
/// in Telegram Desktop (`RadialAnimation`). It grows by whole degrees, for the window to keep only
/// so many pictures of it.
fn length(part: f32) -> f32 {
    (1.0 + 359.0 * part.clamp(0.0, 1.0)).round() / 360.0
}

fn turning(ring: String, size: f32, period: Duration) -> Svg {
    let turns = TimedTransformation::rotation(period, Transformation::default());
    let ring = svg().data(ring.as_bytes()).size(px(size)).flex_shrink_0();
    ring.with_timed_transformation(turns)
}

/// A ring of which there is a `part`, from its top on.
fn ring(size: f32, line: f32, part: f32) -> String {
    let (middle, radius) = (size / 2.0, (size - line) / 2.0);
    let round = 2.0 * PI * radius;
    let arc = round * part;
    format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 {size} {size}'>\
         <circle cx='{middle}' cy='{middle}' r='{radius}' fill='none' stroke='#000' \
         stroke-width='{line}' stroke-linecap='round' stroke-dasharray='{arc:.3} {:.3}' \
         transform='rotate(-90 {middle} {middle})'/></svg>",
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
