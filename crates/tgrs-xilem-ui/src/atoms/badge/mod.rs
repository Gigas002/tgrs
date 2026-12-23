//! Small pill badge atom (unread counter or reaction pill).

use crate::atoms::label::label;
use xilem::{
    Color, FontWeight, WidgetView,
    masonry::{layout::Length, properties::Padding},
    style::Style,
    view::sized_box,
};

use crate::tokens::Theme;

/// Small pill badge (e.g. unread counter or reaction pill).
pub fn badge<State: 'static>(
    text: String,
    bg: Color,
    fg: Color,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    sized_box(
        label(text)
            .text_size(theme.typography.micro)
            .weight(FontWeight::SEMI_BOLD)
            .color(fg),
    )
    .padding(Padding::from_vh(Length::px(2.0), Length::px(7.0)))
    .background_color(bg)
    .corner_radius(Length::px(10.0))
}
