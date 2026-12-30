//! Buttons, on gpui-component's.

use gpui::{App, Div, ElementId, Pixels, Rgba, SharedString, div, prelude::*, px, svg};
use gpui_component::{
    Selectable,
    button::{Button, ButtonCustomVariant, ButtonVariants},
    menu::PopupMenuItem,
};

use crate::{
    icons,
    tokens::{Control, Face, Lettered, NightPalette as P, Outlined, Size, Style, Typeface, clear},
};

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
pub fn icon(path: &'static str, size: f32, color: Rgba) -> gpui::Svg {
    svg()
        .path(icons::drawn(path))
        .size(px(size))
        .flex_shrink_0()
        .text_color(color)
}

/// A button's look, unless the theme says otherwise.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    fg: Rgba,
    fill: Rgba,
    hovered: Rgba,
    padding: [Pixels; 2],
    radius: Pixels,
    style: Style,
}

impl Look {
    /// This look with what `style` sets.
    fn themed(self, style: Style) -> Self {
        Self {
            fg: style.foreground.unwrap_or(self.fg),
            fill: style.background.unwrap_or(self.fill),
            hovered: style.hover.unwrap_or(self.hovered),
            padding: style.padding.unwrap_or(self.padding),
            radius: style.radius.unwrap_or(self.radius),
            style,
        }
    }

    /// An empty button looking so.
    fn button(self, id: impl Into<ElementId>, cx: &App) -> Button {
        let border = self.style.line().map_or_else(clear, |(_, color)| color);
        let colors = ButtonCustomVariant::new(cx)
            // Of the border: what is behind the button is set below
            .color(border.into())
            .foreground(self.fg.into())
            .hover(self.hovered.into())
            .active(self.hovered.into());
        let [x, y] = self.padding;
        Button::new(id)
            .custom(colors)
            .h_auto()
            .px(x)
            .py(y)
            .rounded(self.radius)
            .bg(self.fill)
            .outlined(&self.style)
    }
}

/// `label` in `face`; gpui-component's own label has a fixed size.
fn words(label: SharedString, face: Face) -> Div {
    div().whitespace_nowrap().face(face).child(label)
}

/// A button of a panel, with an icon, a text or both.
#[derive(Debug, Clone, Default)]
pub struct PanelButton {
    /// The SVG's path.
    pub icon: Option<&'static str>,
    /// Its text.
    pub text: Option<SharedString>,
    /// What it opens is open, or what it turns on is on.
    pub active: bool,
    /// It is the main thing to do.
    pub main: bool,
    /// The color of what is on it; `None` for that of other such buttons.
    pub color: Option<Rgba>,
}

/// How large the buttons of a panel are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanelLook {
    /// Width and height of an icon.
    pub icon: Pixels,
    /// Around it: at its sides, and over and under it.
    pub padding: [Pixels; 2],
}

impl Default for PanelLook {
    fn default() -> Self {
        Self {
            icon: px(20.0),
            padding: [px(7.0); 2],
        }
    }
}

/// A round button with the SVG at `path`; `active` while what it opens is open.
pub fn icon_button(id: impl Into<ElementId>, path: &'static str, active: bool, cx: &App) -> Button {
    let button = PanelButton {
        icon: Some(path),
        active,
        ..PanelButton::default()
    };
    panel_button(id, button, PanelLook::default(), cx)
}

/// `button`, for a panel whose buttons have this `look`.
pub fn panel_button(
    id: impl Into<ElementId>,
    button: PanelButton,
    panel: PanelLook,
    cx: &App,
) -> Button {
    /// The button, for what is on it.
    const GROUP: &str = "panel-button";

    let PanelButton { active, main, .. } = button;
    let style = Control::IconButton.style_unless(active);
    let color = if main {
        P::send()
    } else if active {
        P::accent_text()
    } else {
        let usual = || style.foreground.unwrap_or_else(P::text_secondary);
        button.color.unwrap_or_else(usual)
    };
    let look = Look {
        fg: color,
        fill: if active { P::icon_active() } else { clear() },
        hovered: P::surface_elevated(),
        padding: panel.padding,
        radius: panel.icon,
        style: Style::default(),
    }
    .themed(Style {
        foreground: None,
        ..style
    });
    let hovered = if active || main || P::icon_hover().a == 0.0 {
        color
    } else {
        P::icon_hover()
    };
    let name = button.text.clone();
    let icon = button.icon.map(|path| {
        let icon = icon(path, panel.icon.into(), color);
        icon.group_hover(GROUP, move |icon| icon.text_color(hovered))
    });
    let words = button.text.map(|text| {
        let words = words(text, Typeface::button()).text_color(color);
        words.group_hover(GROUP, move |words| words.text_color(hovered))
    });
    let inside = div()
        .h(panel.icon)
        .flex()
        .items_center()
        .gap(px(6.0))
        .children(icon)
        .children(words);
    look.button(id, cx)
        .group(GROUP)
        .selected(active)
        .when_some(name, Button::accessibility_label)
        .child(inside)
}

/// A button saying `label`.
pub fn text_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: ButtonKind,
    cx: &App,
) -> Button {
    let raised = (P::surface_elevated(), P::surface_elevated_hover());
    let (fg, (fill, hovered)) = match kind {
        ButtonKind::Primary => (P::on_accent(), (P::button(), P::button_hover())),
        ButtonKind::Plain => (P::text_primary(), raised),
        ButtonKind::Danger => (P::danger(), raised),
        ButtonKind::Quiet => (P::accent_text(), (clear(), raised.0)),
    };
    let look = Look {
        fg,
        fill,
        hovered,
        padding: [px(12.0), px(6.0)],
        radius: Size::radius(),
        style: Style::default(),
    };
    let style = Control::Button.style_unless(kind != ButtonKind::Plain);
    let label = label.into();
    look.themed(style)
        .button(id, cx)
        .accessibility_label(label.clone())
        .child(words(label, Typeface::button()))
}

/// The main thing to do on a page, as wide as there is space.
pub fn wide_button(id: impl Into<ElementId>, label: impl Into<SharedString>, cx: &App) -> Button {
    let look = Look {
        fg: P::on_accent(),
        fill: P::button(),
        hovered: P::button_hover(),
        padding: [px(0.0); 2],
        radius: Size::radius(),
        style: Style::default(),
    };
    let label = label.into();
    look.button(id, cx)
        .w_full()
        .h(px(42.0))
        .accessibility_label(label.clone())
        .child(words(label, Typeface::scaled(14.0, 20.0).bold()))
}

/// A button saying `label` in `face`, with nothing around it until the pointer is over it.
pub(crate) fn quiet_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    face: Face,
    padding: Pixels,
    cx: &App,
) -> Button {
    let look = Look {
        fg: P::accent_text(),
        fill: clear(),
        hovered: P::surface_elevated(),
        padding: [padding, px(0.0)],
        radius: Size::radius(),
        style: Style::default(),
    };
    let label = label.into();
    look.button(id, cx)
        .accessibility_label(label.clone())
        .child(words(label, face))
}

/// Another thing to do, as a line of text with a line under it while the mouse is over it.
pub fn link(id: impl Into<ElementId>, label: impl Into<SharedString>, cx: &App) -> Button {
    let look = Look {
        fg: P::accent_text(),
        fill: clear(),
        hovered: clear(),
        padding: [px(0.0); 2],
        radius: px(0.0),
        style: Style::default(),
    };
    let label = label.into();
    let line = words(label.clone(), Typeface::scaled(13.0, 18.0))
        .border_b_1()
        .border_color(clear())
        .group_hover(label.clone(), |line| line.border_color(P::accent_text()));
    look.button(id, cx)
        .group(label.clone())
        .accessibility_label(label)
        .child(line)
}

/// The buttons' font, as small as the small text.
fn small_button_font() -> Face {
    Face {
        size: Size::small(),
        ..Typeface::button()
    }
}

/// A small rounded button of a group, such as a tab or a filter.
pub fn chip(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    cx: &App,
) -> Button {
    let (fg, fill, hovered) = if active {
        (P::on_accent(), P::accent(), P::accent_hover())
    } else {
        (
            P::text_primary(),
            P::surface_elevated(),
            P::surface_elevated_hover(),
        )
    };
    let look = Look {
        fg,
        fill,
        hovered,
        padding: [px(12.0), px(4.0)],
        radius: Size::pill(),
        style: Style::default(),
    };
    let label = label.into();
    look.themed(Control::Chip.style_unless(active))
        .button(id, cx)
        .accessibility_label(label.clone())
        .child(words(label, small_button_font()))
}

/// A tab of a bar, underlined while it is shown.
pub fn tab(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    cx: &App,
) -> Button {
    let look = Look {
        fg: if active {
            P::accent_text()
        } else {
            P::text_secondary()
        },
        fill: clear(),
        hovered: clear(),
        padding: [px(8.0), px(5.0)],
        radius: px(0.0),
        style: Style::default(),
    };
    let label = label.into();
    let line = if active { P::accent_text() } else { clear() };
    look.themed(Control::Tab.style_unless(active))
        .button(id, cx)
        .accessibility_label(label.clone())
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .child(words(label, small_button_font()))
                .child(div().h(px(2.0)).bg(line)),
        )
}

/// An entry of a menu; `danger` for what destroys something.
pub fn menu_item(
    icon_path: Option<&'static str>,
    label: impl Into<SharedString>,
    danger: bool,
) -> PopupMenuItem {
    let label = label.into();
    let text = label.clone();
    let item = PopupMenuItem::element(move |_, _| {
        let style = Control::Menu.style();
        let color = if danger {
            P::danger()
        } else {
            style.foreground.unwrap_or_else(P::text_primary)
        };
        let [x, y] = style.padding.unwrap_or_default();
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .px(x)
            .py(y)
            .children(icon_path.map(|path| icon(path, 15.0, color)))
            .child(words(text.clone(), Typeface::button()).text_color(color))
    });
    item.accessibility_label(label)
}

#[cfg(test)]
mod tests;
