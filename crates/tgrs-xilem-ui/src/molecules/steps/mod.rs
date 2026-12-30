//! What to do, one after the other.

use xilem::{
    TextAlign, WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::{Padding, types::CrossAxisAlignment},
    },
    style::Style,
    view::{FlexExt, flex_col, flex_row, sized_box},
};

use crate::{
    atoms::label::{lettered, paragraph},
    tokens::Theme,
};

/// Where the words begin: the number is before that.
const INDENT: f64 = 20.0;

/// `steps`, each with its number before it.
pub fn numbered_steps<State: 'static>(
    steps: &[&str],
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    let face = theme.scaled(13.0, 18.0);
    let color = theme.palette.text_primary;
    let step = |(at, words): (usize, &&str)| {
        let number = lettered(format!("{}.", at + 1), face.bold())
            .text_alignment(TextAlign::End)
            .color(color);
        // Between them is a space
        let number = sized_box(number).padding(Padding {
            right: Length::px(f64::from(face.size) * 0.26),
            ..Padding::ZERO
        });
        let words = paragraph(words, face, color, TextAlign::Start);
        flex_row((number.width(Length::px(INDENT)), words.flex(1.0)))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(Length::ZERO)
            .padding(Padding {
                top: Length::px(8.0),
                ..Padding::ZERO
            })
            .width(Dim::Stretch)
    };
    let steps: Vec<_> = steps.iter().enumerate().map(step).collect();
    flex_col(steps).gap(Length::ZERO).width(Dim::Stretch)
}
