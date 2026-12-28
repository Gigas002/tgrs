//! Crisp 1px horizontal and vertical hairline divider atoms.

use crate::atoms::label::label;
use xilem::{
    Color, WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::Dimensions,
    },
    style::Style,
    view::sized_box,
};

use crate::tokens::Theme;

fn line<State: 'static>(color: Color) -> impl WidgetView<State> + use<State> {
    sized_box(label(""))
        .dims(Dimensions::new(Dim::Stretch, Dim::Fixed(Length::px(1.0))))
        .background_color(color)
}

/// Crisp 1px horizontal hairline divider matching Telegram Desktop's pane seams.
pub fn h_divider<State: 'static>(theme: Theme) -> impl WidgetView<State> + use<State> {
    line(theme.palette.border)
}

/// The line between the parts of one panel.
pub fn separator<State: 'static>(theme: Theme) -> impl WidgetView<State> + use<State> {
    line(theme.palette.separator)
}

/// Crisp 1px vertical hairline divider between sidebar, chat pane, and drawer.
pub fn v_divider<State: 'static>(theme: Theme) -> impl WidgetView<State> + use<State> {
    sized_box(label(""))
        .dims(Dimensions::new(Dim::Fixed(Length::px(1.0)), Dim::Stretch))
        .background_color(theme.palette.border)
}
