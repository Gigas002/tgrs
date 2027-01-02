//! The buttons of bots, in rows from side to side: under a message, or to answer with.

use gpui::{
    Corners, Div, ElementId, Pixels, Rgba, Role, SharedString, Stateful, div, prelude::*, px,
};

use super::bubble::cornered;
use crate::{
    atoms::{button::icon, label::line, ripple::ripple_corners},
    tokens::{Face, NightPalette as P, Size},
};

/// A button of a bot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotButton {
    /// What it says.
    pub label: SharedString,
    /// The SVG in its corner.
    pub icon: Option<&'static str>,
}

/// What the buttons are under.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Under {
    /// A message; their lower corners are as round as this, the left one first.
    Message([Pixels; 2]),
    /// The text to send: they are answers.
    Field,
}

/// How large the SVG in the corner of a button is, and how far from its edges.
const ICON: [f32; 2] = [10.0, 4.0];
/// How far over the middle of a button under a message its words are.
const RAISED: Pixels = px(1.0);

/// What buttons look like there.
struct Look {
    height: Pixels,
    gap: Pixels,
    x: Pixels,
    text: Pixels,
    raised: Pixels,
    /// Behind them, behind the one under the pointer, of what they say and of the wave of a press.
    colors: [Rgba; 4],
    /// How round the corners of all of them are, clockwise from the top left one.
    corners: [Pixels; 4],
}

/// How round the corners between them are.
fn small_corner() -> Pixels {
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
                raised: px(0.0),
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
fn corners(all: [Pixels; 4], at: [usize; 2], rows: usize, in_row: usize) -> [Pixels; 4] {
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

/// These `rows` of buttons, those in a row equally wide, with IDs that begin with `id`. `press`
/// gives the one at a row and a place in it what it does.
pub fn bot_buttons(
    id: &str,
    rows: &[Vec<BotButton>],
    under: Under,
    press: impl Fn(Stateful<Div>, [usize; 2]) -> Stateful<Div>,
) -> Div {
    let look = under.look();
    let [fill, hovered, color, wave] = look.colors;
    let shown = rows.iter().enumerate().map(|(at, buttons)| {
        let shown = buttons.iter().enumerate().map(|(nth, button)| {
            let [size, margin] = ICON;
            let mark = button.icon.map(|path| {
                let mark = icon(path, size, color).absolute();
                mark.top(px(margin)).right(px(margin))
            });
            let round = corners(look.corners, [at, nth], rows.len(), buttons.len());
            let [top_left, top_right, bottom_right, bottom_left] = round;
            let waves = ripple_corners(
                wave,
                Corners {
                    top_left,
                    top_right,
                    bottom_right,
                    bottom_left,
                },
            );
            let shown = div()
                .id(ElementId::Name(format!("{id}-{at}-{nth}").into()))
                .role(Role::Button)
                .aria_label(button.label.clone())
                .relative()
                .min_w_0()
                .h(look.height)
                .px(look.x)
                .pb(look.raised * 2.0)
                .flex()
                .items_center()
                .justify_center()
                .bg(fill)
                .hover(move |button| button.bg(hovered))
                .cursor_pointer()
                .children(waves)
                .child(line(
                    button.label.clone(),
                    Face::from(look.text).bold(),
                    color,
                ))
                .children(mark);
            press(cornered(shown, round), [at, nth])
        });
        let columns = u16::try_from(buttons.len()).unwrap_or(u16::MAX);
        div()
            .grid()
            .grid_cols(columns)
            .gap(look.gap)
            .children(shown)
    });
    let all = div().flex().flex_col().gap(look.gap).children(shown);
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
