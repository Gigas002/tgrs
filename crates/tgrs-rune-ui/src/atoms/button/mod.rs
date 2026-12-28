//! Buttons, to give a press handler to.

use rune::{Color, Cursor, El, el, tok::TextStyle};

use super::label::text;
use crate::{
    icons::{icon, name},
    tokens::{NightPalette as P, Size, Typeface},
};

/// Width and height of an [`icon_button`].
pub const ICON_BUTTON: f32 = 34.0;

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

/// The buttons' font, as small as the small text.
fn small_font() -> TextStyle {
    TextStyle {
        size: Size::small(),
        ..Typeface::button()
    }
}

/// `element` as something that can be pressed, by the keyboard as well.
pub fn pressable(element: El) -> El {
    element
        .role("button")
        .focusable(true)
        .focus_ring(1.0, 0.0, P::accent())
        .cursor(Cursor::Pointer)
}

/// A round button with the SVG at `path`; `active` while what it opens is open.
pub fn icon_button(path: &'static str, active: bool) -> El {
    let color = if active {
        P::accent_text()
    } else {
        P::text_secondary()
    };
    round_button(path, color, active)
}

/// An [`icon_button`] for the main thing to do.
pub fn main_icon_button(path: &'static str) -> El {
    round_button(path, P::accent_text(), false)
}

fn round_button(path: &'static str, color: Color, active: bool) -> El {
    let fill = if active {
        P::surface_elevated()
    } else {
        P::surface_elevated().alpha(0.0)
    };
    pressable(el().size(ICON_BUTTON, ICON_BUTTON).center())
        .key(name(path))
        .label(name(path))
        .radius(ICON_BUTTON / 2.0)
        .fill(fill)
        .hover_fill(P::surface_elevated())
        .child(icon(path, 20.0, color))
}

/// A button saying `label`.
pub fn text_button(label: impl Into<String>, kind: ButtonKind) -> El {
    let raised = (P::surface_elevated(), P::surface_hover());
    let (fg, (fill, hovered)) = match kind {
        ButtonKind::Primary => (P::on_accent(), (P::accent(), P::accent_hover())),
        ButtonKind::Plain => (P::text_primary(), raised),
        ButtonKind::Danger => (P::danger(), raised),
        ButtonKind::Quiet => (P::accent_text(), (raised.0.alpha(0.0), raised.0)),
    };
    pressable(el().px(12.0).py(6.0).radius(8.0).center())
        .fill(fill)
        .hover_fill(hovered)
        .child(text(label, Typeface::button(), fg))
}

/// A small rounded button of a group, such as a tab or a filter.
pub fn chip(label: impl Into<String>, active: bool) -> El {
    let (fg, fill, hovered) = if active {
        (P::on_accent(), P::accent(), P::accent_hover())
    } else {
        let hovered = P::surface_selected_hover();
        (P::text_primary(), P::surface_elevated(), hovered)
    };
    pressable(el().px(12.0).py(4.0).radius(13.0).center())
        .a11y_selected(active)
        .fill(fill)
        .hover_fill(hovered)
        .child(text(label, small_font(), fg))
}

/// A tab of a bar, underlined while it is shown.
pub fn tab(label: impl Into<String>, active: bool) -> El {
    let (color, line) = if active {
        (P::accent_text(), P::accent_text())
    } else {
        (P::text_secondary(), P::accent_text().alpha(0.0))
    };
    pressable(el().px(8.0).py(5.0).center())
        .a11y_selected(active)
        .border_sides([0.0, 0.0, 2.0, 0.0], line)
        .child(text(label, small_font(), color))
}

/// An entry of a menu, as wide as the menu; `danger` for what destroys something.
pub fn menu_item(label: impl Into<String>, danger: bool) -> El {
    let color = if danger {
        P::danger()
    } else {
        P::text_primary()
    };
    el().role("menuitem")
        .focusable(true)
        .cursor(Cursor::Pointer)
        .px(12.0)
        .py(6.0)
        .radius(8.0)
        .focus_highlight(P::surface_elevated())
        .hover_fill(P::surface_elevated())
        .child(text(label, Typeface::button(), color))
}

/// An emoji to pick, in a square `size` wide.
pub fn emoji_button(emoji: &str, size: f32) -> El {
    pressable(el().size(size, size).radius(8.0).center())
        .label(emoji)
        .hover_fill(P::surface_elevated())
        .child(text(emoji, size * 0.55, P::text_primary()))
}
