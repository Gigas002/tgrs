//! Circular initials avatar atom.

use crate::atoms::label::label;
use xilem::{
    Color, FontWeight, WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::{
            Dimensions,
            types::{CrossAxisAlignment, MainAxisAlignment},
        },
    },
    style::Style,
    view::{flex_row, sized_box},
};

use crate::tokens::Theme;

/// True circular initials avatar (`42×42`, fixed size so flex never squishes it).
pub fn avatar<State: 'static>(
    initials: String,
    bg: Color,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    avatar_sized(initials, bg, 42.0, theme)
}

/// Circular initials avatar at a custom diameter (`33px` for incoming group rows, `42px` for chat rows).
pub fn avatar_sized<State: 'static>(
    initials: String,
    bg: Color,
    size: f64,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    let font_size = if size <= 35.0 {
        theme.typography.small
    } else {
        theme.typography.body
    };
    sized_box(
        flex_row((label(initials)
            .text_size(font_size)
            .weight(FontWeight::SEMI_BOLD)
            .color(theme.palette.accent_fg),))
        .main_axis_alignment(MainAxisAlignment::Center)
        .cross_axis_alignment(CrossAxisAlignment::Center),
    )
    .background_color(bg)
    .corner_radius(Length::px(size / 2.0))
    .dims(Dimensions::new(
        Dim::Fixed(Length::px(size)),
        Dim::Fixed(Length::px(size)),
    ))
}
