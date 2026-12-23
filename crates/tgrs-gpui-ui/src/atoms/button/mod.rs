//! Buttons, on gpui-component's.

use gpui::{ElementId, SharedString, prelude::*, px, svg};
use gpui_component::{
    Selectable,
    button::{Button, ButtonVariants},
};

use crate::tokens::NightPalette;

/// Width and height of an [`icon_button`].
const ICON_BUTTON: f32 = 34.0;

/// What a [`text_button`] is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    /// The main thing to do.
    Primary,
    /// Another thing to do.
    Plain,
    /// Destroys something.
    Danger,
    /// Another thing to do, without a background.
    Quiet,
}

/// `path`'s SVG in `color`.
pub fn icon(path: &'static str, size: f32, color: gpui::Rgba) -> gpui::Svg {
    svg()
        .path(path)
        .size(px(size))
        .flex_shrink_0()
        .text_color(color)
}

/// A round button with the SVG at `path`; `active` while what it opens is open.
pub fn icon_button(id: impl Into<ElementId>, path: &'static str, active: bool) -> Button {
    round_button(id).selected(active).child(icon(
        path,
        20.,
        if active {
            NightPalette::accent_text()
        } else {
            NightPalette::text_secondary()
        },
    ))
}

/// An [`icon_button`] for the main thing to do.
pub fn main_icon_button(id: impl Into<ElementId>, path: &'static str) -> Button {
    round_button(id).child(icon(path, 20., NightPalette::accent_text()))
}

fn round_button(id: impl Into<ElementId>) -> Button {
    Button::new(id)
        .ghost()
        .size(px(ICON_BUTTON))
        .rounded(px(ICON_BUTTON / 2.0))
}

/// A button saying `label`.
pub fn text_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: ButtonKind,
) -> Button {
    let button = Button::new(id).label(label);
    match kind {
        ButtonKind::Primary => button.primary(),
        ButtonKind::Plain => button,
        ButtonKind::Danger => button.text_color(NightPalette::danger()),
        ButtonKind::Quiet => button.ghost().text_color(NightPalette::accent_text()),
    }
}

/// A small rounded button of a group, such as a tab or a filter.
pub fn chip(id: impl Into<ElementId>, label: impl Into<SharedString>, active: bool) -> Button {
    let button = Button::new(id)
        .h(px(26.))
        .rounded(px(13.))
        .text_xs()
        .label(label);
    if active { button.primary() } else { button }
}
