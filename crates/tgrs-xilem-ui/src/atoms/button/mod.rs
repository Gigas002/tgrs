//! Button atoms: SVG icon button, accent SVG button, text icon button, and chip button.

use crate::atoms::label::label;
use xilem::{
    FontWeight, WidgetView,
    masonry::{layout::Length, properties::Padding},
    style::Style,
    view::button,
};

use crate::{classes::ClassExt, icons::svg_icon, tokens::Theme};

/// Borderless circular/rounded SVG icon button with native Masonry hover feedback.
pub fn svg_icon_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    icon: &'static str,
    active: bool,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let color = if active {
        theme.palette.accent_text
    } else {
        theme.palette.text_secondary
    };
    let class = if active {
        "icon-btn-active"
    } else {
        "icon-btn"
    };
    button(svg_icon(icon, color, 20.0), on_click)
        .with_class(class)
        .corner_radius(Length::px(18.0))
        .padding(Padding::all(Length::px(7.0)))
}

/// Accent-tinted transparent SVG icon button (used for Telegram's blue Send plane).
pub fn svg_accent_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    icon: &'static str,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    button(svg_icon(icon, theme.palette.accent_text, 20.0), on_click)
        .with_class("icon-btn")
        .corner_radius(Length::px(18.0))
        .padding(Padding::all(Length::px(7.0)))
}

/// Borderless text/icon button with native Masonry hover feedback.
pub fn icon_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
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
    let class = if active {
        "icon-btn-active"
    } else {
        "icon-btn"
    };
    button(
        label(text)
            .text_size(theme.typography.small)
            .weight(FontWeight::MEDIUM)
            .color(fg),
        on_click,
    )
    .with_class(class)
    .corner_radius(Length::px(8.0))
    .padding(Padding::from_vh(Length::px(6.0), Length::px(10.0)))
}

/// Subtle pill button used for primary CTAs and reaction chips, with hover feedback.
pub fn chip_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    text: String,
    active: bool,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let class = if active {
        "chip-btn-primary"
    } else {
        "chip-btn"
    };
    let fg = if active {
        theme.palette.accent_fg
    } else {
        theme.palette.text_primary
    };
    button(
        label(text)
            .text_size(theme.typography.small)
            .weight(FontWeight::MEDIUM)
            .color(fg),
        on_click,
    )
    .with_class(class)
    .corner_radius(Length::px(theme.spacing.pill_radius))
    .padding(Padding::from_vh(Length::px(6.0), Length::px(14.0)))
}
