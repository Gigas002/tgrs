//! The theme from `theme.toml`: its overrides laid over the design system's defaults
//! ([`tgrs_ratatui_ui::tokens::theme`]); problems are warnings, and the entries skipped.

use ratatui::{
    style::{Color, Modifier, Style},
    widgets::BorderType,
};
use tgrs_ratatui_ui::tokens::theme::{HighlightDefinition, default_definitions};

use crate::config::theme::{
    BorderShape, BorderShapeOptions, HighlightLink, HighlightOptions, ThemeFile,
};
pub use tgrs_ratatui_ui::tokens::{
    groups::{BorderSurface, HighlightGroup},
    theme::{DEFAULT_SELECTION_MARKER, Theme},
};

#[derive(Clone, Copy, Debug)]
enum ColorOverride {
    Set(Color),
    Clear,
}

#[derive(Clone, Copy, Debug, Default)]
struct HighlightPatch {
    style: Style,
    foreground: Option<ColorOverride>,
    background: Option<ColorOverride>,
}

/// Applies `file` over the built-in defaults; problems are added to `warnings` and the
/// offending entries ignored.
pub fn resolve(file: &ThemeFile, warnings: &mut Vec<String>) -> Theme {
    let mut definitions = default_definitions();
    apply_highlight_overrides(&mut definitions, file, warnings);
    let shapes: &BorderShapeOptions = file.border_shapes();
    Theme::new(
        &definitions,
        shapes.default.map(border_type),
        std::array::from_fn(|index| shapes.get(BorderSurface::ALL[index]).map(border_type)),
        file.selection_marker().unwrap_or(DEFAULT_SELECTION_MARKER),
        warnings,
    )
}

const fn border_type(shape: BorderShape) -> BorderType {
    match shape {
        BorderShape::Plain => BorderType::Plain,
        BorderShape::Rounded => BorderType::Rounded,
        BorderShape::Double => BorderType::Double,
        BorderShape::Thick => BorderType::Thick,
        BorderShape::LightDoubleDashed => BorderType::LightDoubleDashed,
        BorderShape::HeavyDoubleDashed => BorderType::HeavyDoubleDashed,
        BorderShape::LightTripleDashed => BorderType::LightTripleDashed,
        BorderShape::HeavyTripleDashed => BorderType::HeavyTripleDashed,
        BorderShape::LightQuadrupleDashed => BorderType::LightQuadrupleDashed,
        BorderShape::HeavyQuadrupleDashed => BorderType::HeavyQuadrupleDashed,
        BorderShape::QuadrantInside => BorderType::QuadrantInside,
        BorderShape::QuadrantOutside => BorderType::QuadrantOutside,
    }
}

fn apply_highlight_overrides(
    definitions: &mut [HighlightDefinition; HighlightGroup::COUNT],
    file: &ThemeFile,
    warnings: &mut Vec<String>,
) {
    for (&group, options) in file.highlights() {
        let definition = &mut definitions[group as usize];
        if let Some(link) = options.link {
            definition.link = match link {
                HighlightLink::Inherit(group) => Some(group),
                HighlightLink::Detached => None,
            };
        }
        let patch = highlight_patch(group, options, warnings);
        definition.style = definition.style.patch(patch.style);
        apply_color_override(
            &mut definition.style.fg,
            &mut definition.clear_foreground,
            patch.foreground,
        );
        apply_color_override(
            &mut definition.style.bg,
            &mut definition.clear_background,
            patch.background,
        );
    }
}

fn apply_color_override(
    channel: &mut Option<Color>,
    clear: &mut bool,
    override_value: Option<ColorOverride>,
) {
    match override_value {
        Some(ColorOverride::Set(color)) => {
            *channel = Some(color);
            *clear = false;
        }
        Some(ColorOverride::Clear) => {
            *channel = None;
            *clear = true;
        }
        None => {}
    }
}

fn highlight_patch(
    group: HighlightGroup,
    options: &HighlightOptions,
    warnings: &mut Vec<String>,
) -> HighlightPatch {
    let mut patch = HighlightPatch::default();
    if let Some(raw) = options.foreground.as_deref() {
        patch.foreground = parse_color_override(group, "foreground", raw, warnings);
    }
    if let Some(raw) = options.background.as_deref() {
        patch.background = parse_color_override(group, "background", raw, warnings);
    }
    for (enabled, modifier) in [
        (options.bold, Modifier::BOLD),
        (options.italic, Modifier::ITALIC),
        (options.dim, Modifier::DIM),
        (options.underline, Modifier::UNDERLINED),
        (options.strikethrough, Modifier::CROSSED_OUT),
    ] {
        if let Some(enabled) = enabled {
            patch.style = if enabled {
                patch.style.add_modifier(modifier)
            } else {
                patch.style.remove_modifier(modifier)
            };
        }
    }
    patch
}

fn parse_color_override(
    group: HighlightGroup,
    field: &str,
    raw: &str,
    warnings: &mut Vec<String>,
) -> Option<ColorOverride> {
    if raw == "none" {
        return Some(ColorOverride::Clear);
    }
    match parse_color(raw) {
        Some(color) => Some(ColorOverride::Set(color)),
        None => {
            warnings.push(format!(
                "[highlight.{}] {field} = \"{raw}\" is not a supported color and was ignored",
                group.name()
            ));
            None
        }
    }
}

/// `terminal_default`, the 16 ANSI color names, or `#RRGGBB` (`#` optional).
pub fn parse_color(value: &str) -> Option<Color> {
    match value {
        "terminal_default" => Some(Color::Reset),
        "black" => Some(Color::Black),
        "red" => Some(Color::Red),
        "green" => Some(Color::Green),
        "yellow" => Some(Color::Yellow),
        "blue" => Some(Color::Blue),
        "magenta" => Some(Color::Magenta),
        "cyan" => Some(Color::Cyan),
        "gray" => Some(Color::Gray),
        "dark_gray" => Some(Color::DarkGray),
        "light_red" => Some(Color::LightRed),
        "light_green" => Some(Color::LightGreen),
        "light_yellow" => Some(Color::LightYellow),
        "light_blue" => Some(Color::LightBlue),
        "light_magenta" => Some(Color::LightMagenta),
        "light_cyan" => Some(Color::LightCyan),
        "white" => Some(Color::White),
        raw => parse_hex_color(raw),
    }
}

fn parse_hex_color(value: &str) -> Option<Color> {
    let hex = value.strip_prefix('#').unwrap_or(value);
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let channel = |range| u8::from_str_radix(&hex[range], 16).ok();
    Some(Color::Rgb(channel(0..2)?, channel(2..4)?, channel(4..6)?))
}
