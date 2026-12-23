//! Telegram Desktop-style folder tab atom with active underline indicator.

use crate::atoms::label::label;
use xilem::{
    Color, FontWeight, WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::{Dimensions, Padding, types::CrossAxisAlignment},
    },
    style::Style,
    view::{button, flex_col, sized_box},
};

use crate::{classes::ClassExt, tokens::Theme};

/// Telegram Desktop-style folder tab with a 2px `#5288C1` underline when active.
pub fn folder_tab<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    text: String,
    active: bool,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let fg = if active {
        theme.palette.accent_text
    } else {
        theme.palette.text_secondary
    };
    let indicator_bg = if active {
        theme.palette.accent
    } else {
        Color::TRANSPARENT
    };
    let content = flex_col((
        label(text)
            .text_size(theme.typography.small)
            .weight(if active {
                FontWeight::SEMI_BOLD
            } else {
                FontWeight::MEDIUM
            })
            .color(fg),
        sized_box(label(""))
            .dims(Dimensions::new(Dim::Stretch, Dim::Fixed(Length::px(2.0))))
            .background_color(indicator_bg)
            .corner_radius(Length::px(1.0)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(Length::px(6.0));

    button(content, on_click)
        .with_class("folder-tab")
        .corner_radius(Length::px(6.0))
        .padding(Padding::from_vh(Length::px(6.0), Length::px(10.0)))
}
