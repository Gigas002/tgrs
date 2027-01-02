//! A code with a cell for each of its digits, as Telegram Desktop's `intro_code_input` has it.

use rune::{Anim, Beat, Curve, Easing, El, Sequence, Transition, el, row};

use crate::{
    atoms::label::text,
    tokens::{NightPalette as P, Typeface},
};

/// Width and height of a cell.
const CELL: (f32, f32) = (40.0, 50.0);
/// Between two of them.
const GAP: f32 = 10.0;
/// Seconds a digit needs to come or to go.
const DIGIT: f32 = 0.12;

/// An even way from one place to the next.
const EVEN: Easing = Easing::cubic(0.0, 0.0, 1.0, 1.0);

/// From one side to the other and back to the middle.
const SHAKE: &[Beat] = &[
    aside(0.0, 0.0),
    aside(0.05, 4.0),
    aside(0.1, -4.0),
    aside(0.15, 4.0),
    aside(0.2, -4.0),
    aside(0.25, 4.0),
    aside(0.3, 0.0),
];

const fn aside(at: f64, by: f32) -> Beat {
    Beat::new(at).translate(by, 0.0).easing(EVEN)
}

/// One cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cell {
    /// What is in it.
    pub digit: Option<char>,
    /// The next digit goes there.
    pub active: bool,
    /// The code was wrong.
    pub wrong: bool,
    /// How often it was shaken; it is once more whenever that changes.
    pub shaken: u32,
}

/// `cells` side by side, each with what the caller adds to it by its number.
pub fn cells(cells: impl IntoIterator<Item = Cell>, with: impl Fn(usize, El) -> El) -> El {
    let cells = cells.into_iter().enumerate();
    row()
        .gap(GAP)
        .children(cells.map(|(at, one)| with(at, cell(at, one))))
}

fn cell(at: usize, cell: Cell) -> El {
    let line = if cell.wrong {
        P::field_error()
    } else if cell.active {
        P::field_cell_active()
    } else {
        P::field_cell_line()
    };
    let digit = cell.digit.map(|digit| {
        let even = |seconds| -> Anim { Curve::tween(seconds, EVEN).into() };
        // It comes from a little under its place, and gets smaller until it is gone
        let comes = Transition::offset(0.0, CELL.1 * 0.2).combined(Transition::opacity());
        text(digit, Typeface::scaled(20.0, 27.0), P::text_primary())
            .key(format!("digit {digit}"))
            .transition(Transition::asymmetric(comes, Transition::scale(0.0)))
            .transition_motion(even(DIGIT), even(DIGIT))
            .transition_opacity_motion(even(DIGIT), even(DIGIT))
    });
    let inside = el()
        // Another one is shaken from the start
        .key(format!("cell {at} {}", cell.shaken))
        .transition(Transition::none())
        .w(CELL.0)
        .h(CELL.1)
        .center()
        .radius(8.0)
        .fill(P::field_cell())
        .border(2.0, line)
        .children(digit);
    let inside = if cell.shaken > 0 {
        inside.sequence(Sequence::new(SHAKE).release())
    } else {
        inside
    };
    el().key(format!("cell {at}")).shrink_by(0.0).child(inside)
}
