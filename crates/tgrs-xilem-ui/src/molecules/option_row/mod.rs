//! A line of the main menu, of Settings or of a profile.

use xilem::{
    WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::{Padding, types::CrossAxisAlignment},
    },
    style::Style,
    view::{FlexExt, flex_row, sized_box},
};

use crate::{
    atoms::{label::label, line::line, push_button::button, switch::switch},
    classes::ClassExt,
    icons::svg_icon,
    tokens::Theme,
};

/// Width of an icon.
const ICON: f64 = 24.0;
/// Between what a line says and what it is set to.
const GAP: f64 = 12.0;

/// What a line says.
#[derive(Debug, Clone, Default)]
pub struct OptionRow {
    /// The SVG before it.
    pub icon: Option<&'static str>,
    /// What it is.
    pub label: String,
    /// What it is set to; may be empty.
    pub value: String,
    /// Whether what it turns on and off is on.
    pub on: Option<bool>,
    /// It ends something.
    pub danger: bool,
}

/// Where the parts of a line are. The numbers are those of Telegram Desktop's `.style` files.
#[derive(Debug, Clone, Copy)]
pub struct Place {
    /// Its height.
    height: f64,
    /// The left of its icon.
    icon: f64,
    /// The left of what it says.
    text: f64,
    /// What is free at its right.
    right: f64,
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
    /// The same without an icon (`settingsButtonNoIcon`).
    pub const PLAIN_SETTING: Self = Self {
        height: 38.0,
        text: 22.0,
        ..Self::SETTING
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
}

/// `option` as a line that does `on_click` when it is clicked.
pub fn option_row<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    option: OptionRow,
    place: Place,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let palette = theme.palette;
    let own = |usual| {
        if option.danger { palette.danger } else { usual }
    };
    let letters = theme.scaled(place.letters, 20.0);
    let letters = if place.bold { letters.bold() } else { letters };
    let before = |left, right| Padding {
        left: Length::px(left),
        right: Length::px(right),
        ..Padding::ZERO
    };
    let icon = option.icon.map(|path| {
        let drawn = sized_box(svg_icon(path, own(palette.option_icon), ICON));
        drawn.padding(before(place.icon, place.text - place.icon - ICON))
    });
    let left = if icon.is_some() { 0.0 } else { place.text };
    let words = line(&option.label, letters, own(palette.option_text));
    let words = sized_box(words).padding(before(left, 0.0));
    let value = Some(&option.value).filter(|value| !value.is_empty());
    let value = value.map(|value| {
        let value = line(value, letters, own(palette.option_value));
        sized_box(value).padding(before(GAP, 0.0))
    });
    let on = option.on.map(|on| {
        let shown = sized_box(switch(on, theme));
        shown.padding(before(GAP, 0.0))
    });
    let shown = flex_row((icon, words.flex(1.0), value, on))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::ZERO)
        .padding(before(0.0, place.right))
        .dims((Dim::Stretch, Dim::Stretch));
    button(shown, on_click)
        .with_class("option-row")
        .dims((Dim::Stretch, Length::px(place.height)))
}

/// What is between two kinds of settings (`boxDividerHeight`).
pub fn option_divider<State: 'static>(theme: Theme) -> impl WidgetView<State> + use<State> {
    sized_box(label(""))
        .dims((Dim::Stretch, Length::px(8.0)))
        .background_color(theme.palette.option_divider)
}
