//! Atomic Xilem views for `tgrs-gui` (Telegram Desktop Night aesthetic).

use xilem::{
    Color, FontWeight, WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::{
            Dimensions, Padding,
            types::{CrossAxisAlignment, MainAxisAlignment},
        },
    },
    style::Style,
    view::{button, flex_col, flex_row, label, sized_box},
};

use crate::{
    classes::ClassExt,
    icons::{Icon, IconTone, svg_icon},
    tokens::Theme,
};

/// Crisp 1px horizontal hairline divider matching Telegram Desktop's pane seams.
pub fn h_divider<State: 'static>(theme: Theme) -> impl WidgetView<State> + use<State> {
    sized_box(label(""))
        .dims(Dimensions::new(Dim::Stretch, Dim::Fixed(Length::px(1.0))))
        .background_color(theme.palette.border)
}

/// Crisp 1px vertical hairline divider between sidebar, chat pane, and drawer.
pub fn v_divider<State: 'static>(theme: Theme) -> impl WidgetView<State> + use<State> {
    sized_box(label(""))
        .dims(Dimensions::new(Dim::Fixed(Length::px(1.0)), Dim::Stretch))
        .background_color(theme.palette.border)
}

/// Small pill badge (e.g. unread counter or reaction pill).
pub fn badge<State: 'static>(
    text: String,
    bg: Color,
    fg: Color,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    sized_box(
        label(text)
            .text_size(theme.typography.micro)
            .weight(FontWeight::SEMI_BOLD)
            .color(fg),
    )
    .padding(Padding::from_vh(Length::px(2.0), Length::px(7.0)))
    .background_color(bg)
    .corner_radius(Length::px(10.0))
}

/// True circular initials avatar (`42×42`, fixed size so flex never squishes it).
pub fn avatar<State: 'static>(
    initials: String,
    bg: Color,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    sized_box(
        flex_row((label(initials)
            .text_size(theme.typography.body)
            .weight(FontWeight::SEMI_BOLD)
            .color(theme.palette.accent_fg),))
        .main_axis_alignment(MainAxisAlignment::Center)
        .cross_axis_alignment(CrossAxisAlignment::Center),
    )
    .background_color(bg)
    .corner_radius(Length::px(21.0))
    .dims(Dimensions::new(
        Dim::Fixed(Length::px(42.0)),
        Dim::Fixed(Length::px(42.0)),
    ))
}

/// Secondary muted label (timestamps, snippets, subtitles).
pub fn muted_label<State: 'static>(
    text: String,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    label(text)
        .text_size(theme.typography.small)
        .color(theme.palette.text_secondary)
        .line_break_mode(xilem::masonry::properties::LineBreaking::Clip)
}

/// Heading label for headers and modals.
pub fn heading_label<State: 'static>(
    text: String,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    label(text)
        .text_size(theme.typography.heading)
        .weight(FontWeight::SEMI_BOLD)
        .color(theme.palette.text_primary)
        .line_break_mode(xilem::masonry::properties::LineBreaking::Clip)
}

/// Borderless circular/rounded SVG icon button with native Masonry hover feedback.
pub fn svg_icon_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    icon: Icon,
    active: bool,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let tone = if active {
        IconTone::Accent
    } else {
        IconTone::Muted
    };
    let class = if active {
        "icon-btn-active"
    } else {
        "icon-btn"
    };
    button(svg_icon(icon, tone, 20.0), on_click)
        .with_class(class)
        .corner_radius(Length::px(18.0))
        .padding(Padding::all(Length::px(7.0)))
}

/// Accent-tinted transparent SVG icon button (used for Telegram's blue Send plane).
pub fn svg_accent_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    icon: Icon,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    button(svg_icon(icon, IconTone::Accent, 20.0), on_click)
        .with_class("icon-btn")
        .corner_radius(Length::px(18.0))
        .padding(Padding::all(Length::px(7.0)))
}

/// Borderless text/icon button with native Masonry hover feedback.
pub fn icon_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    text: String,
    active: bool,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let fg = if active {
        theme.palette.accent_text
    } else {
        theme.palette.text_secondary
    };
    let class = if active {
        "icon-btn-active"
    } else {
        "icon-btn"
    };
    button(
        label(text)
            .text_size(theme.typography.small)
            .weight(FontWeight::MEDIUM)
            .color(fg),
        on_click,
    )
    .with_class(class)
    .corner_radius(Length::px(8.0))
    .padding(Padding::from_vh(Length::px(6.0), Length::px(10.0)))
}

/// Telegram Desktop-style folder tab with a 2px `#5288C1` underline when active.
pub fn folder_tab<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    text: String,
    active: bool,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let fg = if active {
        theme.palette.accent_text
    } else {
        theme.palette.text_secondary
    };
    let indicator_bg = if active {
        theme.palette.accent
    } else {
        Color::TRANSPARENT
    };
    let content = flex_col((
        label(text)
            .text_size(theme.typography.small)
            .weight(if active {
                FontWeight::SEMI_BOLD
            } else {
                FontWeight::MEDIUM
            })
            .color(fg),
        sized_box(label(""))
            .dims(Dimensions::new(Dim::Stretch, Dim::Fixed(Length::px(2.0))))
            .background_color(indicator_bg)
            .corner_radius(Length::px(1.0)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(Length::px(6.0));

    button(content, on_click)
        .with_class("folder-tab")
        .corner_radius(Length::px(6.0))
        .padding(Padding::from_vh(Length::px(6.0), Length::px(10.0)))
}

/// Subtle pill button used for primary CTAs and reaction chips, with hover feedback.
pub fn chip_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    text: String,
    active: bool,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let class = if active {
        "chip-btn-primary"
    } else {
        "chip-btn"
    };
    let fg = if active {
        theme.palette.accent_fg
    } else {
        theme.palette.text_primary
    };
    button(
        label(text)
            .text_size(theme.typography.small)
            .weight(FontWeight::MEDIUM)
            .color(fg),
        on_click,
    )
    .with_class(class)
    .corner_radius(Length::px(theme.spacing.pill_radius))
    .padding(Padding::from_vh(Length::px(6.0), Length::px(14.0)))
}

/// Centered subtle date/system pill inside the chat canvas (e.g. `Today`).
pub fn date_pill<State: 'static>(
    text: String,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    flex_row((sized_box(
        label(text)
            .text_size(theme.typography.micro)
            .weight(FontWeight::MEDIUM)
            .color(theme.palette.text_primary),
    )
    .padding(Padding::from_vh(Length::px(3.0), Length::px(12.0)))
    .background_color(theme.palette.date_pill)
    .corner_radius(Length::px(12.0)),))
    .main_axis_alignment(MainAxisAlignment::Center)
}

/// Subtle bottom status toast/banner with a single top hairline divider.
pub fn status_banner<State: 'static>(
    text: String,
    is_error: bool,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    let fg = if is_error {
        theme.palette.danger
    } else {
        theme.palette.text_secondary
    };
    flex_col((
        h_divider(theme),
        flex_row((label(text).text_size(theme.typography.micro).color(fg),))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .padding(Padding::from_vh(
                Length::px(4.0),
                Length::px(theme.spacing.md),
            ))
            .background_color(theme.palette.surface),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(Length::px(0.0))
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
mod tests {
    use super::*;

    #[test]
    fn initials_extracts_up_to_two_letters() {
        assert_eq!(initials_of("Alice Bob"), "AB");
        assert_eq!(initials_of("telegram"), "T");
        assert_eq!(initials_of("   "), "?");
    }
}
