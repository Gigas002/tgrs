//! Buttons, on gpui-component's.

use gpui::{ElementId, SharedString, div, prelude::*, px, svg};
use gpui_component::{
    Selectable,
    button::{Button, ButtonVariants},
    menu::PopupMenuItem,
};

use crate::tokens::{Face, Lettered, NightPalette, Size, Typeface};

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

/// A button with `label` in `face`; gpui-component's own label has a fixed size.
fn labeled(id: impl Into<ElementId>, label: impl Into<SharedString>, face: Face) -> Button {
    let label = label.into();
    Button::new(id)
        .accessibility_label(label.clone())
        .child(div().whitespace_nowrap().face(face).child(label))
}

/// A button saying `label`.
pub fn text_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: ButtonKind,
) -> Button {
    let button = labeled(id, label, Typeface::button());
    match kind {
        ButtonKind::Primary => button.primary(),
        ButtonKind::Plain => button,
        ButtonKind::Danger => button.text_color(NightPalette::danger()),
        ButtonKind::Quiet => button.ghost().text_color(NightPalette::accent_text()),
    }
}

/// A small rounded button of a group, such as a tab or a filter.
pub fn chip(id: impl Into<ElementId>, label: impl Into<SharedString>, active: bool) -> Button {
    let face = Face {
        size: Size::small(),
        ..Typeface::button()
    };
    let button = labeled(id, label, face).h(px(26.)).rounded(px(13.));
    if active { button.primary() } else { button }
}

/// An entry of a menu; `danger` for what destroys something.
pub fn menu_item(label: impl Into<SharedString>, danger: bool) -> PopupMenuItem {
    let label = label.into();
    let text = label.clone();
    let item = PopupMenuItem::element(move |_, _| {
        div()
            .face(Typeface::button())
            .when(danger, |item| item.text_color(NightPalette::danger()))
            .child(text.clone())
    });
    item.accessibility_label(label)
}
