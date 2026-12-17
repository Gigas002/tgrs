//! Clean flat clickable row molecule for menus, drawers, and lists.

use xilem::{
    WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::{Padding, types::CrossAxisAlignment},
    },
    style::Style,
    view::{button, flex_col, label},
};

use crate::{atoms::label::muted_label, classes::ClassExt, tokens::Theme};

/// Clean flat clickable row for Telegram Desktop menus, drawers, and lists, with hover feedback.
pub fn action_row<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    primary: String,
    secondary: Option<String>,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let content = flex_col((
        label(primary)
            .text_size(theme.typography.body)
            .color(theme.palette.text_primary),
        secondary.map(|s| muted_label(s, theme)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(2.0))
    .width(Dim::Stretch);

    button(content, on_click)
        .with_class("action-row")
        .corner_radius(Length::px(8.0))
        .padding(Padding::from_vh(Length::px(9.0), Length::px(12.0)))
        .width(Dim::Stretch)
}
