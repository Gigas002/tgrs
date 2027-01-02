//! The buttons of bots, in rows from side to side: under a message, or to answer with.

use rune::{Color, El, col, el, row};

use crate::{
    atoms::{button::pressable, label::strong_line, ripple::ripple_corners},
    icons::icon,
    tokens::{NightPalette as P, Size},
};

/// A button of a bot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BotButton<'a> {
    /// What it says.
    pub label: &'a str,
    /// The SVG in its corner.
    pub icon: Option<&'static str>,
}

/// What the buttons are under.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Under {
    /// A message; their lower corners are as round as this, the left one first.
    Message([f32; 2]),
    /// The text to send: they are answers.
    Field,
}

/// How large the SVG in the corner of a button is, and how far from its edges.
const ICON: [f32; 2] = [10.0, 4.0];
/// How far over the middle of a button under a message its words are.
const RAISED: f32 = 1.0;

/// What buttons look like there.
struct Look {
    height: f32,
    gap: f32,
    x: f32,
    text: f32,
    raised: f32,
    /// Behind them, behind the one under the pointer, of what they say and of the wave of a press.
    colors: [Color; 4],
    /// How round the corners of all of them are, clockwise from the top left one.
    corners: [f32; 4],
}

/// How round the corners between them are.
fn small_corner() -> f32 {
    Size::bubble_radius().min(Size::bubble_tail())
}

impl Under {
    fn look(self) -> Look {
        match self {
            Self::Message([left, right]) => Look {
                height: Size::bot_button_height(),
                gap: Size::bot_button_gap(),
                x: Size::bot_button_x(),
                text: Size::service_text(),
                raised: RAISED,
                colors: [
                    P::bot_button(),
                    P::bot_button_hover(),
                    P::bot_button_text(),
                    P::bot_ripple(),
                ],
                corners: [small_corner(), small_corner(), right, left],
            },
            Self::Field => Look {
                height: Size::answer_button_height(),
                gap: Size::answer_button_gap(),
                x: Size::answer_button_x(),
                text: Size::answer_button_text(),
                raised: 0.0,
                colors: [
                    P::answer_button(),
                    P::answer_button_hover(),
                    P::answer_button_text(),
                    P::answer_ripple(),
                ],
                corners: [Size::bubble_radius(); 4],
            },
        }
    }
}

/// How round the corners of the button `at` this row and place in it are, if those of all of
/// them are as round as `all`.
fn corners(all: [f32; 4], at: [usize; 2], rows: usize, in_row: usize) -> [f32; 4] {
    let [top, bottom] = [at[0] == 0, at[0] + 1 == rows];
    let [left, right] = [at[1] == 0, at[1] + 1 == in_row];
    let outer = [top && left, top && right, bottom && right, bottom && left];
    std::array::from_fn(|corner| {
        if outer[corner] {
            all[corner]
        } else {
            small_corner()
        }
    })
}

/// These `rows` of buttons, those in a row equally wide. `press` gives the one at a row and a
/// place in it what it does.
pub fn bot_buttons(
    rows: &[Vec<BotButton<'_>>],
    under: Under,
    press: impl Fn(El, [usize; 2]) -> El,
) -> El {
    let look = under.look();
    let [fill, hovered, color, wave] = look.colors;
    let shown = rows.iter().enumerate().map(|(at, buttons)| {
        let shown = buttons.iter().enumerate().map(|(nth, button)| {
            let [size, margin] = ICON;
            let mark = button.icon.map(|path| {
                let mark = icon(path, size, color).a11y_hidden();
                mark.pin(None, Some(margin), Some(margin), None)
            });
            let words = strong_line(button.label, look.text, color).shrink();
            let shown = el()
                .h(look.height)
                .min_w(0.0)
                .px(look.x)
                .pb(look.raised * 2.0)
                .center();
            let round = corners(look.corners, [at, nth], rows.len(), buttons.len());
            let shown = pressable(shown)
                .label(button.label)
                .corners(round)
                .fill(fill)
                .hover_fill(hovered);
            let shown = ripple_corners(shown, wave, round);
            let shown = shown.child(words).children(mark);
            press(shown, [at, nth]).key(format!("button-{at}-{nth}"))
        });
        let row = row().equal_columns(buttons.len()).gap(look.gap);
        row.key(format!("buttons-{at}")).children(shown)
    });
    let all = col().gap(look.gap).children(shown);
    match under {
        Under::Message(_) => all,
        Under::Field => all
            .pl(Size::answers_left())
            .pr(Size::answers_right())
            .py(Size::answers_y()),
    }
}

#[cfg(test)]
mod tests;
