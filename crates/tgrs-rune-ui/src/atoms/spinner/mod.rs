//! Something is being waited for, and nobody knows how long; or how much of it is there.

use std::{cell::RefCell, f32::consts::TAU, f64::consts::PI};

use rune::{
    Color, Curve, Easing, El, LineCap, Live, LoopSpec, OwnedIcon, Path, Shape, canvas, el, icon,
    row,
};

use super::label::line as text_line;
use crate::tokens::{Motion, NightPalette as P, Size};

#[cfg(test)]
mod tests;

/// A part of a ring, `size` wide, that turns; its line is `line` wide.
pub fn spinner(size: f32, line: f32, color: Color) -> El {
    let spinner = if Motion::get().breathing_spinner {
        breathing(size, line, color)
    } else {
        steady(size, line, color)
    };
    spinner.role("progressbar")
}

/// One that is always as long.
fn steady(size: f32, line: f32, color: Color) -> El {
    /// How much of the ring there is, in radians.
    const LENGTH: f32 = TAU * 0.3;
    /// Seconds a turn takes.
    const PERIOD: f64 = 1.0;

    let middle = size / 2.0;
    let arc = Path::arc([middle, middle], middle - line / 2.0, 0.0, LENGTH);
    let arc = Shape::new().stroke_path(&arc, line, LineCap::Round, color);
    canvas(arc)
        .size(size, size)
        .looping(LoopSpec::rotation(PERIOD))
}

/// Seconds a [`breathing`] ring takes to grow and to shrink again.
const BREATH: u32 = 3;
/// How much of the ring there is at least and at most.
const ARCS: [f64; 2] = [0.0625, 0.75];

/// One that grows at its front and then shrinks at its end while it turns once a second, as
/// Telegram Desktop's (`InfiniteRadialAnimation`).
fn breathing(size: f32, line: f32, color: Color) -> El {
    let ring = ring(Ring::Breathing, size, line);
    icon(ring, size).color(color).icon_anim_fps(0.0)
}

/// What happens to a ring from the beginning of its picture to the end.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Ring {
    /// That of [`breathing`].
    Breathing,
    /// That of [`loaded`].
    Filling,
}

/// The picture of such a ring, the same one each time it is asked for.
fn ring(ring: Ring, size: f32, line: f32) -> OwnedIcon {
    type Known = (Ring, [f32; 2], OwnedIcon);
    thread_local! {
        static RINGS: RefCell<Vec<Known>> = const { RefCell::new(Vec::new()) };
    }
    RINGS.with_borrow_mut(|rings| {
        let of = (ring, [size, line]);
        if let Some((.., known)) = rings.iter().find(|(kind, sizes, _)| (*kind, *sizes) == of) {
            return known.clone();
        }
        let svg = match ring {
            Ring::Breathing => ring_svg(size, line),
            Ring::Filling => filling_svg(size, line),
        };
        let picture = OwnedIcon::from_parts(format!("{ring:?} {size} {line}"), size, svg);
        rings.push((ring, [size, line], picture.clone()));
        picture
    })
}

fn ring_svg(size: f32, line: f32) -> String {
    /// When it begins and ends to grow, and to shrink, as parts of a breath.
    const TIMES: &str = "0;0.166667;0.5;0.666667;1";
    /// Even, but for growing and shrinking, which are half a wave of a sine.
    const SPLINES: &str = "0 0 1 1;0.3642 0 0.6358 1;0 0 1 1;0.3642 0 0.6358 1";
    /// Breaths until it is where it was at first: 16 times 11/16 of a turn.
    const BREATHS: u32 = 16;

    let (middle, radius) = (f64::from(size) / 2.0, f64::from(size - line) / 2.0);
    let round = 2.0 * PI * radius;
    let [least, most] = ARCS.map(|arc| arc * round);
    let dashes = [least, least, most, most, least];
    let dashes = dashes.map(|arc| format!("{arc:.3} {:.3}", round - arc));
    // It goes on where its end was after the breath before
    let ahead = (ARCS[1] - ARCS[0]) * 360.0;
    let starts = (0..BREATHS).map(|breath| (f64::from(breath) * ahead) % 360.0);
    let starts: Vec<_> = starts
        .map(|angle| format!("{angle} {middle} {middle}"))
        .collect();
    let animate = |what: &str, values: &str| {
        format!(
            "<animate attributeName='{what}' dur='{BREATH}s' repeatCount='indefinite' \
             calcMode='spline' keyTimes='{TIMES}' keySplines='{SPLINES}' values='{values}'/>"
        )
    };
    let turn = |how: &str, seconds: u32, values: &str| {
        format!(
            "<animateTransform attributeName='transform' type='rotate' calcMode='{how}' \
             dur='{seconds}s' repeatCount='indefinite' values='{values}'/>"
        )
    };
    format!(
        "<g><g><circle cx='{middle}' cy='{middle}' r='{radius}' fill='none' \
         stroke='currentColor' stroke-width='{line}' stroke-linecap='round' \
         stroke-dasharray='{}'>{}{}</circle>{}</g>{}</g>",
        dashes[0],
        animate("stroke-dasharray", &dashes.join(";")),
        animate("stroke-dashoffset", &format!("0;0;0;0;{:.3}", least - most)),
        turn("discrete", BREATH * BREATHS, &starts.join(";")),
        turn(
            "linear",
            1,
            &format!("0 {middle} {middle};360 {middle} {middle}")
        ),
    )
}

/// A ring that is the longer the more of its picture has passed. There is something of it for
/// nothing, too, as in Telegram Desktop (`RadialAnimation`).
fn filling_svg(size: f32, line: f32) -> String {
    /// Seconds it takes: Rune draws 30 pictures of each, so there is one for each degree.
    const TAKES: u32 = 12;

    let (middle, radius) = (f64::from(size) / 2.0, f64::from(size - line) / 2.0);
    let round = 2.0 * PI * radius;
    let least = round / 360.0;
    let first = format!("{least:.3} {:.3}", round - least);
    format!(
        "<circle cx='{middle}' cy='{middle}' r='{radius}' fill='none' stroke='currentColor' \
         stroke-width='{line}' stroke-linecap='round' \
         transform='rotate(-90 {middle} {middle})' stroke-dasharray='{first}'>\
         <animate attributeName='stroke-dasharray' dur='{TAKES}s' fill='freeze' \
         values='{first};{round:.3} 0'/></circle>"
    )
}

/// As much of a ring as is there of something that is loaded, a `part` from 0 to 1, to put on a
/// circle that is `size` wide; its line is `line` wide and as far from the edge as half of that.
/// It turns, slower than a [`spinner`], and grows by and by when there is more.
pub fn loaded(size: f32, line: f32, part: &Live<f32>, color: Color) -> El {
    /// Seconds a turn takes.
    const PERIOD: f64 = 3.0;
    /// How it grows: half of the way in 350 ms, as in Telegram Desktop, and ever slower.
    const GROWS: Curve = Curve::tween(1.7, Easing::cubic(1.0 / 3.0, 1.0, 2.0 / 3.0, 1.0));

    let (outer, edge) = (size - line, line / 2.0);
    icon(ring(Ring::Filling, outer, line), outer)
        .color(color)
        .live_icon_progress(part.smooth_with(GROWS))
        .looping(LoopSpec::rotation(PERIOD))
        .absolute(edge, edge)
        .role("progressbar")
}

/// `inner`, which is `size` wide, with a spinner around it.
pub fn spinner_around(inner: Option<El>, size: f32, color: Color) -> El {
    /// Width of the line.
    const LINE: f32 = 3.0;
    /// From what is inside to the line.
    const GAP: f32 = 1.5;

    let outer = size + 2.0 * (GAP + LINE);
    el().size(outer, outer)
        .center()
        .children(inner)
        .child(spinner(outer, LINE, color).absolute(0.0, 0.0))
}

/// A spinner on a disc, to put over a corner of the window; `text` beside it says what is
/// waited for.
pub fn waiting(text: Option<&str>) -> El {
    /// Width of the disc.
    const DISC: f32 = 30.0;

    let turns =
        el().size(DISC, DISC)
            .shrink_by(0.0)
            .center()
            .child(spinner(20.0, 2.0, P::placeholder()));
    let text = text.map(|text| {
        let text = text_line(text, Size::body(), P::text_secondary());
        row().pl(4.0).pr(14.0).child(text)
    });
    row()
        .h(DISC)
        .items_center()
        .radius(DISC / 2.0)
        .fill(P::surface())
        .border(1.0, P::border())
        .child(turns)
        .children(text)
}
