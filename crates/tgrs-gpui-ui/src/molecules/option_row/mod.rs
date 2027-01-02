//! A line of the main menu, of Settings or of a profile.

use gpui::{Div, ElementId, Role, SharedString, Stateful, div, prelude::*, px};

use crate::{
    atoms::{
        button::icon,
        label::{line, text},
        ripple::ripple,
        switch::switch,
    },
    tokens::{NightPalette as P, Typeface},
};

/// Width of an icon.
const ICON: f32 = 24.0;
/// Between what a line says and what it is set to.
const GAP: f32 = 12.0;

/// What a line says.
#[derive(Debug, Clone, Default)]
pub struct OptionRow {
    /// The SVG before it.
    pub icon: Option<&'static str>,
    /// What it is.
    pub label: SharedString,
    /// What it is set to; may be empty.
    pub value: SharedString,
    /// Whether what it turns on and off is on.
    pub on: Option<bool>,
    /// It ends something.
    pub danger: bool,
}

/// Where the parts of a line are. The numbers are those of Telegram Desktop's `.style` files.
#[derive(Debug, Clone, Copy)]
pub struct Place {
    /// Its height.
    height: f32,
    /// The left of its icon.
    icon: f32,
    /// The left of what it says.
    text: f32,
    /// What is free at its right.
    right: f32,
    /// The size of its letters.
    letters: f32,
    /// They are bold.
    bold: bool,
}

impl Place {
    /// In the main menu (`mainMenuButton`).
    pub const MENU: Self = Self {
        height: 40.0,
        icon: 21.0,
        text: 61.0,
        right: 20.0,
        letters: 13.0,
        bold: true,
    };
    /// In Settings (`settingsButton`).
    pub const SETTING: Self = Self {
        height: 40.0,
        icon: 20.0,
        text: 60.0,
        right: 22.0,
        letters: 14.0,
        bold: false,
    };
    /// In a profile (`infoProfileButton`).
    pub const PROFILE: Self = Self {
        height: 38.0,
        icon: 24.0,
        text: 79.0,
        right: 8.0,
        letters: 13.0,
        bold: false,
    };
    /// The same without an icon (`settingsButtonNoIcon`).
    pub const PLAIN_SETTING: Self = Self {
        height: 38.0,
        text: 22.0,
        ..Self::SETTING
    };
}

/// A line that does something when it is clicked, which is the caller's to say.
pub fn option_row(id: impl Into<ElementId>, option: OptionRow, place: Place) -> Stateful<Div> {
    let own = |usual| if option.danger { P::danger() } else { usual };
    let letters = Typeface::scaled(place.letters, 20.0);
    let letters = if place.bold { letters.bold() } else { letters };
    let drawn = option.icon.map(|path| {
        let drawn = icon(path, ICON, own(P::option_icon())).absolute();
        let top = (place.height - ICON) / 2.0;
        drawn.left(px(place.icon)).top(px(top))
    });
    let value = Some(option.value).filter(|value| !value.is_empty());
    let value = value.map(|value| text(value, letters.clone(), own(P::option_value())));
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(option.label.clone())
        .relative()
        .w_full()
        .h(px(place.height))
        .flex_shrink_0()
        .pl(px(place.text))
        .pr(px(place.right))
        .flex()
        .items_center()
        .gap(px(GAP))
        .cursor_pointer()
        .hover(|row| row.bg(P::surface_elevated()))
        .children(ripple(P::ripple(), px(0.0)))
        .children(drawn)
        .child(line(option.label, letters, own(P::option_text())).flex_1())
        .children(value)
        .children(option.on.map(switch))
}

/// What is between two kinds of settings (`boxDividerHeight`).
pub fn option_divider() -> Div {
    let divider = div().w_full().h(px(8.0)).flex_shrink_0();
    divider.bg(P::option_divider())
}
