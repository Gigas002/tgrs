//! Buttons, which look as [`default_properties`](crate::tokens::default_properties) says.

use crate::atoms::{
    badge::{badge, unread_colors},
    label::lettered,
};
use xilem::{
    Color, WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::{Dimensions, types::CrossAxisAlignment},
    },
    style::Style,
    view::{button, flex_row},
};

use crate::{
    classes::ClassExt,
    icons::svg_icon,
    tokens::{Control, Face, Theme},
};

/// The size of an icon on a button.
const ICON: f64 = 20.0;

/// What a [`panel_button`] shows.
#[derive(Debug, Clone, Default)]
pub struct PanelButton {
    /// Its SVG.
    pub icon: Option<&'static str>,
    /// Its text.
    pub text: Option<String>,
    /// What it opens is open, or what it turns on is on.
    pub active: bool,
    /// It is the main thing to do.
    pub main: bool,
}

/// `look` with round ends, filled only under the pointer or while it is active.
pub fn panel_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    look: PanelButton,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let color = if look.active || look.main {
        theme.palette.accent_text
    } else {
        let own = theme.controls.get(Control::IconButton).foreground;
        own.unwrap_or(theme.palette.text_secondary)
    };
    let class = if look.active {
        "icon-btn-active"
    } else {
        "icon-btn"
    };
    let text = look.text;
    let inside = flex_row((
        look.icon.map(|icon| svg_icon(icon, color, ICON)),
        text.map(|text| lettered(text, theme.faces.button).color(color)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(6.0))
    // Else it takes all of a panel's width
    .dims(Dimensions::new(Dim::MaxContent, Length::px(ICON).into()));
    button(inside, on_click).with_class(class)
}

/// A round button with the SVG `icon`; `active` while what it opens is open.
pub fn svg_icon_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    icon: &'static str,
    active: bool,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let look = PanelButton {
        icon: Some(icon),
        active,
        ..PanelButton::default()
    };
    panel_button(look, theme, on_click)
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

/// The main thing to do on a page, as wide as there is space.
pub fn wide_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    text: &str,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let text = lettered(text, theme.scaled(14.0, 20.0).bold()).color(theme.palette.accent_fg);
    button(text, on_click)
        .with_class("button-wide")
        .dims((Dim::Stretch, Length::px(42.0)))
}

/// A button with nothing around its `text` until the pointer is over it: one of a box, and of
/// a page where Telegram Desktop has the same one.
pub fn dialog_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    text: &str,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let text = lettered(text, theme.scaled(14.0, 20.0).bold()).color(theme.palette.accent_text);
    button(text, on_click)
        .with_class("button-quiet")
        .height(Length::px(34.0))
}

/// Another thing to do, as a line of text with a line under it while the mouse is over it.
pub fn link<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    text: &str,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let text = lettered(text, link_face(&theme)).color(theme.palette.accent_text);
    let height = f64::from(link_face(&theme).line.unwrap_or_default()) + LINK_LINE;
    button(text, on_click)
        .with_class("link")
        .dims((Dim::MaxContent, Length::px(height)))
}

/// The height of the line under a [`link`].
pub(crate) const LINK_LINE: f64 = 1.0;

/// The font of a [`link`].
pub(crate) fn link_face(theme: &Theme) -> Face {
    theme.scaled(13.0, 18.0)
}

/// A button over the messages saying `text`, with how many are `unread`.
pub fn corner_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    text: String,
    unread: i32,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let colors = unread_colors(false, false, theme);
    let inside = flex_row((
        lettered(text, theme.faces.button).color(theme.palette.text_primary),
        (unread > 0).then(|| badge(unread.to_string(), colors, theme)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(theme.spacing.xs))
    .width(Dim::MaxContent);
    button(inside, on_click).with_class("to-down")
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
