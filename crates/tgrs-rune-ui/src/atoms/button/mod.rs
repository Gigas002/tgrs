//! Buttons, to give a press handler to.

use rune::{Color, Cursor, El, el, row, tok::TextStyle};

use super::{
    label::{strong, text},
    ripple::{ripple, ripple_circle},
};
use crate::{
    icons::{icon, name},
    tokens::{Control, NightPalette as P, Size, Typeface},
};

/// From the arrow of an entry of a menu to the right end of the entry.
const ARROW_RIGHT: f32 = 6.0;

/// How large the buttons of a panel are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanelLook {
    /// Width and height of an icon.
    pub icon: f32,
    /// Around it: at its sides, and over and under it.
    pub padding: [f32; 2],
}

impl Default for PanelLook {
    fn default() -> Self {
        Self {
            icon: 20.0,
            padding: [7.0; 2],
        }
    }
}

/// A button of a panel, with an icon, a text or both.
#[derive(Debug, Clone, Default)]
pub struct PanelButton {
    /// The SVG's path.
    pub icon: Option<&'static str>,
    /// Its text.
    pub text: Option<String>,
    /// What it opens is open, or what it turns on is on.
    pub active: bool,
    /// It is the main thing to do.
    pub main: bool,
    /// The color of its icon and its text; that of icon buttons if `None`.
    pub color: Option<Color>,
}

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
    let button = PanelButton {
        icon: Some(path),
        active,
        ..PanelButton::default()
    };
    panel_button(button, PanelLook::default()).key(name(path))
}

/// `button`, for a panel whose buttons have this `look`.
pub fn panel_button(button: PanelButton, look: PanelLook) -> El {
    let PanelButton {
        icon: path,
        text: words,
        active,
        main,
        color,
    } = button;
    let style = Control::IconButton.style_unless(active);
    let color = if main {
        P::send()
    } else if active {
        P::accent_text()
    } else {
        let usual = || style.foreground.unwrap_or_else(P::text_secondary);
        color.unwrap_or_else(usual)
    };
    let hovered = Some(P::icon_hover()).filter(|hovered| hovered.a > 0.0 && !active && !main);
    let fill = if active {
        P::icon_active()
    } else {
        P::surface_elevated().alpha(0.0)
    };
    let label = words
        .clone()
        .or_else(|| path.map(|path| name(path).to_owned()));
    let PanelLook {
        icon: size,
        padding: [x, y],
    } = look;
    let element = pressable(row().px(x).py(y).gap(6.0).center().shrink_by(0.0))
        .label(label.unwrap_or_default())
        .radius(size)
        .fill(fill)
        .hover_fill(P::surface_elevated());
    let icon_alone = words.is_none();
    // As high without an icon as with one
    let words = words.map(|words| text(words, Typeface::button(), color));
    let words = words.map(|words| row().min_h(size).items_center().child(words));
    let shown = path.map(|path| icon(path, size, color)).into_iter();
    let shown = shown.chain(words).map(|part| match hovered {
        Some(hovered) => part.group_color(hovered),
        None => part,
    });
    let element = style.on(element);
    let wide = Size::icon_ripple();
    let element = if icon_alone && wide > 0.0 {
        ripple_circle(element, P::ripple(), wide)
    } else {
        ripple(element, P::ripple(), style.radius.unwrap_or(size))
    };
    match hovered {
        Some(_) => element.hover_group(),
        None => element,
    }
    .children(shown)
}

/// A button saying `label`.
pub fn text_button(label: impl Into<String>, kind: ButtonKind) -> El {
    let raised = (P::surface_elevated(), P::surface_elevated_hover());
    let (fg, (fill, hovered), wave) = match kind {
        ButtonKind::Primary => {
            let filled = (P::button(), P::button_hover());
            (P::on_accent(), filled, P::button_ripple())
        }
        ButtonKind::Plain => (P::text_primary(), raised, P::ripple()),
        ButtonKind::Danger => (P::danger(), raised, P::danger_ripple()),
        ButtonKind::Quiet => {
            let clear = (raised.0.alpha(0.0), raised.0);
            (P::accent_text(), clear, P::ripple())
        }
    };
    let style = Control::Button.style_unless(kind != ButtonKind::Plain);
    let button = pressable(el().px(12.0).py(6.0).radius(Size::radius()).center())
        .fill(fill)
        .hover_fill(hovered);
    let fg = style.foreground.unwrap_or(fg);
    let radius = style.radius.unwrap_or_else(Size::radius);
    let button = ripple(style.on(button), wave, radius);
    button.child(text(label, Typeface::button(), fg))
}

/// The main thing to do on a page, as wide as there is space.
pub fn wide_button(label: impl Into<String>) -> El {
    let button = pressable(row().w_full().h(42.0).radius(Size::radius()).center())
        .fill(P::button())
        .hover_fill(P::button_hover());
    let button = ripple(button, P::button_ripple(), Size::radius());
    let font = Typeface::scaled(14.0, 20.0);
    button.child(strong(label, font, P::on_accent()))
}

/// Another thing to do, as a line of text with a line under it while the mouse is over it.
pub fn link(label: impl Into<String>) -> El {
    let font = Typeface::scaled(13.0, 18.0);
    pressable(row().shrink_by(0.0))
        .border_sides([0.0, 0.0, 1.0, 0.0], P::accent_text().alpha(0.0))
        .hover_border(P::accent_text())
        .child(text(label, font, P::accent_text()))
}

/// A small rounded button of a group, such as a tab or a filter.
pub fn chip(label: impl Into<String>, active: bool) -> El {
    chip_with_icon(None, label, active)
}

/// A small rounded button with an optional leading SVG icon.
pub fn chip_with_icon(
    icon_path: Option<&'static str>,
    label: impl Into<String>,
    active: bool,
) -> El {
    let (fg, fill, hovered, wave) = if active {
        let wave = P::button_ripple();
        (P::on_accent(), P::accent(), P::accent_hover(), wave)
    } else {
        let hovered = P::surface_elevated_hover();
        let wave = P::ripple();
        (P::text_primary(), P::surface_elevated(), hovered, wave)
    };
    let style = Control::Chip.style_unless(active);
    let chip = pressable(
        row()
            .px(12.0)
            .py(4.0)
            .gap(4.0)
            .radius(Size::pill())
            .center(),
    )
    .a11y_selected(active)
    .fill(fill)
    .hover_fill(hovered);
    let fg = style.foreground.unwrap_or(fg);
    let radius = style.radius.unwrap_or_else(Size::pill);
    let mut chip = ripple(style.on(chip), wave, radius);
    if let Some(path) = icon_path {
        chip = chip.child(icon(path, 12.0, fg));
    }
    chip.child(text(label, small_font(), fg))
}

/// A tab of a bar, underlined while it is shown.
pub fn tab(label: impl Into<String>, active: bool) -> El {
    let color = if active {
        P::accent_text()
    } else {
        P::text_secondary()
    };
    let style = Control::Tab.style_unless(active);
    let tab = pressable(el().px(8.0).py(5.0).center()).a11y_selected(active);
    let fg = style.foreground.unwrap_or(color);
    let radius = style.radius.unwrap_or(0.0);
    let tab = ripple(style.on(tab), P::ripple(), radius);
    let tab = tab.child(text(label, small_font(), fg));
    if !active {
        return tab;
    }
    let line = el().h(2.0).fill(P::accent_text());
    tab.child(line.pin(Some(0.0), None, Some(0.0), Some(0.0)))
}

/// At the sides of an entry of a menu, and over and under it.
fn menu_padding() -> [f32; 2] {
    Control::Menu.style().padding.unwrap_or([12.0, 6.0])
}

/// An entry of a menu, as wide as the menu; `danger` for what destroys something.
pub fn menu_item(icon_path: Option<&'static str>, label: impl Into<String>, danger: bool) -> El {
    let color = if danger {
        P::danger()
    } else {
        let own = Control::Menu.style().foreground;
        own.unwrap_or_else(P::text_primary)
    };
    let style = Control::Menu.style();
    let hovered = style.hover.unwrap_or_else(P::surface_elevated);
    let [x, y] = menu_padding();
    let entry = row()
        .role("menuitem")
        .focusable(true)
        .cursor(Cursor::Pointer)
        .items_center()
        .gap(Size::menu_icon_gap())
        .px(x)
        .py(y)
        .radius(Size::menu_entry_radius())
        .focus_highlight(hovered)
        .hover_fill(hovered);
    let mut entry = ripple(entry, P::menu_ripple(), Size::menu_entry_radius());
    if let Some(path) = icon_path {
        let own = Some(P::menu_icon()).filter(|own| own.a > 0.0 && !danger);
        entry = entry.child(icon(path, Size::menu_icon_size(), own.unwrap_or(color)));
    }
    entry.child(text(label, Typeface::button(), color))
}

/// An `entry` of a menu, which opens another one, with the arrow at `path` at its right end.
pub fn menu_arrow(entry: El, path: &'static str) -> El {
    let size = Size::menu_icon_size();
    let own = Some(P::menu_icon()).filter(|own| own.a > 0.0);
    let arrow = icon(path, size, own.unwrap_or_else(P::text_secondary));
    let place = row()
        .pin(None, Some(0.0), Some(ARROW_RIGHT), Some(0.0))
        .items_center()
        .child(arrow);
    let [x, _] = menu_padding();
    entry.pr(x + size + ARROW_RIGHT).child(place)
}

/// The line between two entries of a menu.
pub fn menu_line() -> El {
    let line = el().w_full().h(Size::menu_line());
    line.my(Size::menu_line_gap()).fill(P::separator())
}

/// An emoji to pick, in a square `size` wide.
pub fn emoji_button(emoji: &str, size: f32) -> El {
    pressable(el().size(size, size).radius(Size::radius()).center())
        .label(emoji)
        .hover_fill(P::surface_elevated())
        .child(text(emoji, size * 0.55, P::text_primary()))
}
