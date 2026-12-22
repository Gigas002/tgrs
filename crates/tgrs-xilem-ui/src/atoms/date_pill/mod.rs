//! Centered subtle date/system pill atom inside the chat canvas.

use crate::atoms::label::label;
use xilem::{
    FontWeight, WidgetView,
    masonry::{
        layout::Length,
        properties::{Padding, types::MainAxisAlignment},
    },
    style::Style,
    view::{flex_row, sized_box},
};

use crate::tokens::Theme;

/// Centered subtle date/system pill inside the chat canvas (e.g. `Today`).
pub fn date_pill<State: 'static>(
    text: String,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    flex_row((sized_box(
        label(text)
            .text_size(theme.typography.micro)
            .weight(FontWeight::MEDIUM)
            .color(theme.palette.text_primary),
    )
    .padding(Padding::from_vh(Length::px(3.0), Length::px(12.0)))
    .background_color(theme.palette.date_pill)
    .corner_radius(Length::px(12.0)),))
    .main_axis_alignment(MainAxisAlignment::Center)
}
