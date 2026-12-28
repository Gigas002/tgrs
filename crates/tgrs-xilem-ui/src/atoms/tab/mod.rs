//! A tab of a bar.

use crate::atoms::label::{label, lettered};
use xilem::{
    Color, WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::{Dimensions, types::CrossAxisAlignment},
    },
    style::Style,
    view::{button, flex_col, sized_box},
};

use crate::{
    classes::ClassExt,
    tokens::{Control, Theme},
};

/// A tab of a bar, underlined while it is shown.
pub fn tab<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    text: String,
    active: bool,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let fg = if active {
        theme.palette.accent_text
    } else {
        let own = theme.controls.get(Control::Tab).foreground;
        own.unwrap_or(theme.palette.text_secondary)
    };
    let indicator_bg = if active {
        theme.palette.accent_text
    } else {
        Color::TRANSPARENT
    };
    let content = flex_col((
        lettered(text, theme.faces.button).color(fg),
        sized_box(label(""))
            .dims(Dimensions::new(Dim::Stretch, Dim::Fixed(Length::px(2.0))))
            .background_color(indicator_bg)
            .corner_radius(Length::px(1.0)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(Length::px(6.0));

    button(content, on_click).with_class(if active { "tab-active" } else { "tab" })
}
