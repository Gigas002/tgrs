//! Circular initials avatar atom and deterministic Telegram tint helper.

use xilem::{
    Color, FontWeight, WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::{
            Dimensions,
            types::{CrossAxisAlignment, MainAxisAlignment},
        },
    },
    style::Style,
    view::{flex_row, label, sized_box},
};

use crate::tokens::Theme;

/// True circular initials avatar (`42×42`, fixed size so flex never squishes it).
pub fn avatar<State: 'static>(
    initials: String,
    bg: Color,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    avatar_sized(initials, bg, 42.0, theme)
}

/// Circular initials avatar at a custom diameter (`33px` for incoming group rows, `42px` for chat rows).
pub fn avatar_sized<State: 'static>(
    initials: String,
    bg: Color,
    size: f64,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    let font_size = if size <= 35.0 {
        theme.typography.small
    } else {
        theme.typography.body
    };
    sized_box(
        flex_row((label(initials)
            .text_size(font_size)
            .weight(FontWeight::SEMI_BOLD)
            .color(theme.palette.accent_fg),))
        .main_axis_alignment(MainAxisAlignment::Center)
        .cross_axis_alignment(CrossAxisAlignment::Center),
    )
    .background_color(bg)
    .corner_radius(Length::px(size / 2.0))
    .dims(Dimensions::new(
        Dim::Fixed(Length::px(size)),
        Dim::Fixed(Length::px(size)),
    ))
}

/// Computes up to two uppercase initials from a display name.
pub fn initials_of(name: &str) -> String {
    let mut chars = name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .flat_map(char::to_uppercase);
    let out: String = chars.by_ref().collect();
    if out.is_empty() { "?".to_owned() } else { out }
}

/// Picks a deterministic Telegram-style avatar/sender tint from a numeric id.
pub fn avatar_color(id: i64) -> Color {
    const COLORS: [Color; 6] = [
        Color::from_rgb8(0xE1, 0x70, 0x76),
        Color::from_rgb8(0xED, 0xA8, 0x6C),
        Color::from_rgb8(0xA6, 0x95, 0xE7),
        Color::from_rgb8(0x7B, 0xC8, 0x62),
        Color::from_rgb8(0x65, 0xAA, 0xDD),
        Color::from_rgb8(0xEE, 0x7A, 0xAE),
    ];
    let idx = (id.unsigned_abs() as usize) % COLORS.len();
    COLORS[idx]
}

#[cfg(test)]
mod tests;
