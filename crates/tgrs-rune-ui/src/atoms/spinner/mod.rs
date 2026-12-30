//! Something is being waited for, and nobody knows how long.

use rune::{Color, El, LineCap, LoopSpec, Path, Shape, canvas, el, row};

use super::label::line as text_line;
use crate::tokens::{NightPalette as P, Size};

/// A part of a ring, `size` wide, that turns; its line is `line` wide.
pub fn spinner(size: f32, line: f32, color: Color) -> El {
    /// How much of the ring there is, in radians.
    const LENGTH: f32 = std::f32::consts::TAU * 0.3;
    /// Seconds a turn takes.
    const PERIOD: f64 = 1.0;

    let middle = size / 2.0;
    let arc = Path::arc([middle, middle], middle - line / 2.0, 0.0, LENGTH);
    let arc = Shape::new().stroke_path(&arc, line, LineCap::Round, color);
    canvas(arc)
        .size(size, size)
        .looping(LoopSpec::rotation(PERIOD))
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
