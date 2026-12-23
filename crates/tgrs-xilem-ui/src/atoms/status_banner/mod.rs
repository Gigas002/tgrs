//! Bottom status toast/banner atom.

use crate::atoms::label::label;
use xilem::{
    WidgetView,
    masonry::{
        layout::Length,
        properties::{Padding, types::CrossAxisAlignment},
    },
    style::Style,
    view::{flex_col, flex_row},
};

use crate::{atoms::divider::h_divider, tokens::Theme};

/// Subtle bottom status toast/banner with a single top hairline divider.
pub fn status_banner<State: 'static>(
    text: String,
    is_error: bool,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    let fg = if is_error {
        theme.palette.danger
    } else {
        theme.palette.text_secondary
    };
    flex_col((
        h_divider(theme),
        flex_row((label(text).text_size(theme.typography.micro).color(fg),))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .padding(Padding::from_vh(
                Length::px(4.0),
                Length::px(theme.spacing.md),
            ))
            .background_color(theme.palette.surface),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(Length::px(0.0))
}
