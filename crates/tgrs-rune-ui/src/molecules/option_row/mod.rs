//! A line of the main menu, of Settings or of a profile.

use rune::{El, el, row};

use crate::{
    atoms::{
        button::pressable,
        label::{line, strong_line, text},
        ripple::ripple,
        switch::switch,
    },
    icons::icon,
    tokens::{NightPalette as P, Typeface},
};

/// Width of an icon.
const ICON: f32 = 24.0;
/// Between what a line says and what it is set to.
const GAP: f32 = 12.0;

/// What a line says.
#[derive(Debug, Clone, Copy, Default)]
pub struct OptionRow<'a> {
    /// The SVG before it.
    pub icon: Option<&'static str>,
    /// What it is.
    pub label: &'a str,
    /// What it is set to; may be empty.
    pub value: &'a str,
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

/// A line that does something when it is clicked.
pub fn option_row(option: OptionRow<'_>, place: Place) -> El {
    let (words, drawn) = if option.danger {
        (P::danger(), P::danger())
    } else {
        (P::option_text(), P::option_icon())
    };
    let label = if place.bold { strong_line } else { line };
    let letters = Typeface::scaled(place.letters, 20.0);
    let drawn = option
        .icon
        .map(|path| icon(path, ICON, drawn).absolute(place.icon, (place.height - ICON) / 2.0));
    let value = if option.danger {
        P::danger()
    } else {
        P::option_value()
    };
    let value =
        (!option.value.is_empty()).then(|| text(option.value, letters, value).shrink_by(0.0));
    let line = row()
        .w_full()
        .h(place.height)
        .shrink_by(0.0)
        .pl(place.text)
        .pr(place.right)
        .gap(GAP)
        .items_center();
    let line = pressable(line)
        .label(option.label)
        .hover_fill(P::surface_elevated());
    ripple(line, P::ripple(), 0.0)
        .children(drawn)
        .child(label(option.label, letters, words).grow(1.0).shrink())
        .children(value)
        .children(option.on.map(switch))
}

/// What is between two kinds of settings (`boxDividerHeight`).
pub fn option_divider() -> El {
    el().w_full()
        .h(8.0)
        .shrink_by(0.0)
        .fill(P::option_divider())
}
