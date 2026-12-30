//! A code with a cell for each of its digits, as Telegram Desktop's `intro_code_input` has it.

use std::time::Duration;

use gpui::{Animation, AnimationExt, AnyElement, Div, ElementId, div, prelude::*, px};

use crate::tokens::{Lettered, NightPalette as P, Typeface};

#[cfg(test)]
mod tests;

/// Width and height of a cell.
const CELL: (f32, f32) = (40.0, 50.0);
/// Between two of them.
const GAP: f32 = 10.0;
/// How long a digit needs to come.
const DIGIT: Duration = Duration::from_millis(120);
/// How long a cell is shaken.
const SHAKE: Duration = Duration::from_millis(300);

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

/// How far aside a cell is when `part` of the time it is shaken for is over: from one side to
/// the other and back to the middle.
fn aside(part: f32) -> f32 {
    const PLACES: [f32; 7] = [0.0, 4.0, -4.0, 4.0, -4.0, 4.0, 0.0];
    let at = part.clamp(0.0, 1.0) * (PLACES.len() - 1) as f32;
    let before = (at as usize).min(PLACES.len() - 2);
    let (from, to) = (PLACES[before], PLACES[before + 1]);
    from + (to - from) * (at - before as f32)
}

/// `cells` side by side, each with what the caller adds to it by its number.
pub fn cells(
    cells: impl IntoIterator<Item = Cell>,
    with: impl Fn(usize, Div) -> AnyElement,
) -> Div {
    let cells = cells.into_iter().enumerate();
    div()
        .flex()
        .gap(px(GAP))
        .children(cells.map(|(at, one)| with(at, cell(at, one))))
}

fn cell(at: usize, cell: Cell) -> Div {
    let line = if cell.wrong {
        P::field_error()
    } else if cell.active {
        P::field_cell_active()
    } else {
        P::field_cell_line()
    };
    let id = |what: &str, which: u32| ElementId::from(format!("{what} {at} {which}"));
    let digit = cell.digit.map(|digit| {
        let comes = Animation::new(DIGIT);
        div()
            .relative()
            .face(Typeface::scaled(20.0, 27.0))
            .text_color(P::text_primary())
            .child(digit.to_string())
            // From a little under its place
            .with_animation(id("digit", digit.into()), comes, |digit, part| {
                digit.top(px(CELL.1 * 0.2 * (1.0 - part))).opacity(part)
            })
    });
    let inside = div()
        .absolute()
        .top_0()
        .left_0()
        .w(px(CELL.0))
        .h(px(CELL.1))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.0))
        .bg(P::field_cell())
        .border_2()
        .border_color(line)
        .children(digit);
    let inside = if cell.shaken > 0 {
        let shake = Animation::new(SHAKE);
        inside
            // Another one is shaken from the start
            .with_animation(id("shaken", cell.shaken), shake, |inside, part| {
                inside.left(px(aside(part)))
            })
            .into_any_element()
    } else {
        inside.into_any_element()
    };
    div()
        .relative()
        .w(px(CELL.0))
        .h(px(CELL.1))
        .flex_shrink_0()
        .child(inside)
}
