//! The buttons of bots, in rows from side to side: under a message, or to answer with.

use xilem::{
    AnyWidgetView, Color, WidgetView,
    masonry::{
        layout::{Dim, Length, UnitPoint},
        properties::Padding,
    },
    style::Style,
    view::{sized_box, zstack},
};

use crate::{
    arrange::{Item, Place, cells, column},
    atoms::{
        line::line,
        pressable::{Fill, pressable},
    },
    icons::svg_icon,
    tokens::{Face, Theme, sides},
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
    Message([f64; 2]),
    /// The text to send: they are answers.
    Field,
}

/// How large the SVG in the corner of a button is, and how far from its edges.
const ICON: [f64; 2] = [10.0, 4.0];
/// How far over the middle of a button under a message its words are.
const RAISED: f64 = 1.0;

/// What buttons look like there.
struct Look {
    height: f64,
    gap: f64,
    x: f64,
    text: f64,
    raised: f64,
    /// Behind them, and behind the one under the pointer.
    colors: [Color; 2],
    /// Of what they say, and of the wave of a press.
    color: Color,
    wave: Color,
    /// How round the corners of all of them are, clockwise from the top left one.
    corners: [f64; 4],
}

/// How round the corners between them are.
const fn small_corner(theme: &Theme) -> f64 {
    theme.spacing.bubble_radius.min(theme.spacing.bubble_tail)
}

impl Under {
    fn look(self, theme: &Theme) -> Look {
        let (palette, sizes) = (theme.palette, theme.spacing);
        let small = small_corner(theme);
        match self {
            Self::Message([left, right]) => Look {
                height: sizes.bot_button_height,
                gap: sizes.bot_button_gap,
                x: sizes.bot_button_x,
                text: sizes.service_text,
                raised: RAISED,
                colors: [palette.bot_button, palette.bot_button_hover],
                color: palette.bot_button_text,
                wave: palette.bot_ripple,
                corners: [small, small, right, left],
            },
            Self::Field => Look {
                height: sizes.answer_button_height,
                gap: sizes.answer_button_gap,
                x: sizes.answer_button_x,
                text: sizes.answer_button_text,
                raised: 0.0,
                colors: [palette.answer_button, palette.answer_button_hover],
                color: palette.answer_button_text,
                wave: palette.answer_ripple,
                corners: [sizes.bubble_radius; 4],
            },
        }
    }
}

/// How round the corners of the button `at` this row and place in it are, if those of all of
/// them are as round as `all`, and the others as `small`.
fn corners(all: [f64; 4], small: f64, at: [usize; 2], rows: usize, in_row: usize) -> [f64; 4] {
    let [top, bottom] = [at[0] == 0, at[0] + 1 == rows];
    let [left, right] = [at[1] == 0, at[1] + 1 == in_row];
    let outer = [top && left, top && right, bottom && right, bottom && left];
    std::array::from_fn(|corner| if outer[corner] { all[corner] } else { small })
}

/// These `rows` of buttons, those in a row equally wide. `press` tells what the one at a row and
/// a place in it does.
pub fn bot_buttons<State, F>(
    rows: &[Vec<BotButton<'_>>],
    under: Under,
    theme: Theme,
    press: &dyn Fn([usize; 2]) -> F,
) -> impl WidgetView<State> + use<State, F>
where
    State: 'static,
    F: Fn(&mut State) + Send + Sync + 'static,
{
    let look = under.look(&theme);
    let face = Face::new(None, look.text as f32, true);
    let shown = rows.iter().enumerate().map(|(at, buttons)| {
        let shown = buttons.iter().enumerate().map(|(nth, button)| {
            let words = line(button.label, face, look.color);
            let words = sized_box(words).padding(Padding {
                left: Length::px(look.x),
                right: Length::px(look.x),
                bottom: Length::px(look.raised * 2.0),
                ..Padding::ZERO
            });
            let whole = (Dim::Stretch, Length::px(look.height));
            let words = zstack((words,)).alignment(UnitPoint::CENTER).dims(whole);
            let mark: Option<Box<AnyWidgetView<State>>> = button.icon.map(|path| {
                let [size, margin] = ICON;
                let mark = sized_box(svg_icon(path, look.color, size));
                let mark = mark.padding(Padding {
                    top: Length::px(margin),
                    right: Length::px(margin),
                    ..Padding::ZERO
                });
                mark.boxed()
            });
            let button = zstack((words, mark)).alignment(UnitPoint::TOP_RIGHT);
            let small = small_corner(&theme);
            let fill = Fill {
                colors: look.colors,
                corners: corners(look.corners, small, [at, nth], rows.len(), buttons.len()),
                bar: None,
                ripple: theme.ripple(look.wave),
            };
            let button = pressable(button.dims(whole), fill, Some(press([at, nth])));
            Item::new(Place::Whole, button)
        });
        Item::new(Place::Whole, cells(look.gap, shown.collect()))
    });
    let around = match under {
        Under::Message(_) => Padding::ZERO,
        Under::Field => Padding {
            left: Length::px(theme.spacing.answers_left),
            right: Length::px(theme.spacing.answers_right),
            ..sides([0.0, theme.spacing.answers_y])
        },
    };
    let all = sized_box(column(look.gap, shown.collect()));
    all.padding(around).width(Dim::Stretch)
}

#[cfg(test)]
mod tests;
