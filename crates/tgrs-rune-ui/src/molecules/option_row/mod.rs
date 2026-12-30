//! A line of the main menu, of Settings or of a profile.

use rune::{El, row};

use crate::{
    atoms::{
        button::pressable,
        label::{line, strong_line},
    },
    icons::icon,
    tokens::{NightPalette as P, Typeface},
};

/// Width of an icon.
const ICON: f32 = 24.0;

/// What a line says.
#[derive(Debug, Clone, Copy, Default)]
pub struct OptionRow<'a> {
    /// The SVG before it.
    pub icon: Option<&'static str>,
    /// What it is.
    pub label: &'a str,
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
}

/// A line that does something when it is clicked.
pub fn option_row(option: OptionRow<'_>, place: Place) -> El {
    let label = if place.bold { strong_line } else { line };
    let letters = Typeface::scaled(place.letters, 20.0);
    let drawn = option.icon.map(|path| {
        icon(path, ICON, P::option_icon()).absolute(place.icon, (place.height - ICON) / 2.0)
    });
    let line = row()
        .w_full()
        .h(place.height)
        .shrink_by(0.0)
        .pl(place.text)
        .pr(place.right)
        .items_center();
    pressable(line)
        .label(option.label)
        .hover_fill(P::surface_elevated())
        .children(drawn)
        .child(
            label(option.label, letters, P::option_text())
                .grow(1.0)
                .shrink(),
        )
}
