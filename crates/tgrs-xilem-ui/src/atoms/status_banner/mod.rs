//! The status bar's text.

use crate::atoms::label::label;
use xilem::{
    WidgetView,
    masonry::{layout::Dim, properties::types::CrossAxisAlignment},
    style::Style,
    view::flex_row,
};

use crate::tokens::{Theme, control::sides};

/// What is going on, or went wrong if `is_error`.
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
    flex_row((label(text).text_size(theme.typography.small).color(fg),))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .padding(sides([theme.spacing.md, 0.0]))
        .width(Dim::Stretch)
}
