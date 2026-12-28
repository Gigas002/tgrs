//! Buttons, which look as [`default_properties`](crate::tokens::default_properties) says.

use crate::atoms::label::lettered;
use xilem::{Color, WidgetView, style::Style, view::button};

use crate::{
    classes::ClassExt,
    icons::svg_icon,
    tokens::{Control, Theme},
};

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
        let own = theme.controls.get(Control::IconButton).foreground;
        own.unwrap_or(theme.palette.text_secondary)
    };
    let class = if active {
        "icon-btn-active"
    } else {
        "icon-btn"
    };
    button(svg_icon(icon, color, 20.0), on_click).with_class(class)
}

/// Accent-tinted transparent SVG icon button (used for Telegram's blue Send plane).
pub fn svg_accent_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    icon: &'static str,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    button(svg_icon(icon, theme.palette.accent_text, 20.0), on_click).with_class("icon-btn")
}

fn lettered_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    text: String,
    (class, fg): (&'static str, Color),
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    button(lettered(text, theme.faces.button).color(fg), on_click).with_class(class)
}

/// A button saying `text`; `main` for the main thing to do.
pub fn text_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    text: String,
    main: bool,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let look = if main {
        ("button-primary", theme.palette.accent_fg)
    } else {
        let own = theme.controls.get(Control::Button).foreground;
        ("button", own.unwrap_or(theme.palette.text_primary))
    };
    lettered_button(text, look, theme, on_click)
}

/// A small rounded button of a group, such as a filter.
pub fn chip<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    text: String,
    active: bool,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let look = if active {
        ("chip-active", theme.palette.accent_fg)
    } else {
        let own = theme.controls.get(Control::Chip).foreground;
        ("chip", own.unwrap_or(theme.palette.text_primary))
    };
    lettered_button(text, look, theme, on_click)
}
