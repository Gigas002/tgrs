//! Bidirectional mapping between Telegram Desktop palette tokens and `tgrs`'s `theme.toml`.

use std::collections::BTreeMap;

use crate::{
    ThemeError,
    archive::{TdesktopThemeArchive, ThemeWallpaper, read_tdesktop_theme, write_tdesktop_theme},
    palette::{Palette, normalize_hex_color, parse_palette, serialize_palette},
};

/// `(tgrs_theme_toml_key, &[tdesktop_token_candidates_in_priority_order])`.
pub const TOKEN_MAP: &[(&str, &[&str])] = &[
    (
        "surface.bg",
        &["sideBarBg", "historyComposeAreaBg", "windowBg"],
    ),
    (
        "surface.window",
        &[
            "windowBg",
            "dialogsBg",
            "topBarBg",
            "historyComposeAreaBg",
            "menuBg",
        ],
    ),
    ("surface.hover", &["dialogsBgOver", "menuBgOver"]),
    ("surface.elevated", &["windowBgOver", "dialogsBgRipple"]),
    ("surface.active", &["dialogsBgActive"]),
    ("surface.toDown", &["historyToDownBg"]),
    ("surface.separator", &["menuSeparatorFg", "shadowFg"]),
    ("text.primary", &["windowFg", "dialogsNameFg"]),
    ("text.secondary", &["dialogsTextFg", "windowSubTextFg"]),
    ("text.date", &["dialogsDateFg"]),
    ("text.accent", &["windowActiveTextFg", "windowBgActive"]),
    ("text.sidebar", &["sideBarTextFg"]),
    ("text.sidebarActive", &["sideBarTextFgActive"]),
    ("text.onAccent", &["windowFgActive", "dialogsUnreadFg"]),
    ("accent.primary", &["windowBgActive", "historySendIconFg"]),
    ("accent.button", &["activeButtonBg", "windowBgActive"]),
    ("accent.unread", &["dialogsUnreadBg"]),
    ("accent.unreadMuted", &["dialogsUnreadBgMuted"]),
    ("accent.online", &["dialogsOnlineBadgeFg"]),
    ("accent.draft", &["dialogsDraftFg"]),
    ("accent.danger", &["attentionButtonFg"]),
    ("message.inBg", &["msgInBg"]),
    ("message.outBg", &["msgOutBg"]),
    ("message.inDate", &["msgInDateFg"]),
    ("message.outDate", &["msgOutDateFg"]),
    ("message.inReplyBar", &["msgInReplyBarColor"]),
    ("message.outReplyBar", &["msgOutReplyBarColor"]),
    ("message.serviceBg", &["msgServiceBg"]),
    ("peer.1", &["historyPeer1NameFg"]),
    ("peer.2", &["historyPeer2NameFg"]),
    ("peer.3", &["historyPeer3NameFg"]),
    ("peer.4", &["historyPeer4NameFg"]),
    ("peer.5", &["historyPeer5NameFg"]),
    ("peer.6", &["historyPeer6NameFg"]),
    ("peer.7", &["historyPeer7NameFg"]),
    ("peer.8", &["historyPeer8NameFg"]),
];

/// Maps a parsed Telegram Desktop [`Palette`] to `tgrs` `[colors]` entries.
pub fn palette_to_tgrs_colors(palette: &Palette) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for &(tgrs_key, candidates) in TOKEN_MAP {
        for &td_key in candidates {
            if let Some(hex) = palette.colors.get(td_key) {
                out.insert(tgrs_key.to_owned(), hex.clone());
                break;
            }
        }
    }
    out
}

/// Escapes a string for safe inclusion inside a TOML basic string literal (`"..."`).
fn escape_toml_basic_string(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                use std::fmt::Write;
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out
}

/// Converts a `.tdesktop-palette` string (and optional `(wallpaper_file_name, tiled)`) into `theme.toml`.
pub fn tdesktop_palette_to_theme_toml(
    palette_src: &str,
    wallpaper: Option<(&str, bool)>,
) -> Result<String, ThemeError> {
    let palette = parse_palette(palette_src)?;
    let colors = palette_to_tgrs_colors(&palette);
    let mut toml = String::from("# Imported from Telegram Desktop theme\n\n[colors]\n");
    for (k, v) in colors {
        toml.push('"');
        toml.push_str(&escape_toml_basic_string(&k));
        toml.push_str("\" = \"");
        toml.push_str(&escape_toml_basic_string(&v));
        toml.push_str("\"\n");
    }
    if let Some((file_name, tiled)) = wallpaper {
        toml.push_str("\n[background]\nimage = \"");
        toml.push_str(&escape_toml_basic_string(file_name));
        toml.push_str("\"\nfit = \"");
        toml.push_str(if tiled { "tile" } else { "cover" });
        toml.push_str("\"\n");
    }
    Ok(toml)
}

/// Converts a `.tdesktop-theme` ZIP (or raw `.tdesktop-palette` UTF-8) byte buffer into
/// `(theme_toml, optional_wallpaper)` without performing any filesystem IO.
pub fn import_tdesktop_bytes(bytes: &[u8]) -> Result<(String, Option<ThemeWallpaper>), ThemeError> {
    if bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06") {
        let archive = read_tdesktop_theme(bytes)?;
        let toml = tdesktop_palette_to_theme_toml(
            &archive.colors_palette,
            archive
                .wallpaper
                .as_ref()
                .map(|wp| (wp.file_name.as_str(), wp.tiled)),
        )?;
        Ok((toml, archive.wallpaper))
    } else {
        let text = std::str::from_utf8(bytes)
            .map_err(|_| ThemeError::InvalidArchive("palette file is not UTF-8".to_owned()))?;
        let toml = tdesktop_palette_to_theme_toml(text, None)?;
        Ok((toml, None))
    }
}

/// Strips a trailing `#` comment that appears outside quoted string literals.
fn strip_toml_comment(line: &str) -> &str {
    let mut in_double = false;
    let mut in_single = false;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if in_double {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_double = false;
            }
        } else if in_single {
            if ch == '\'' {
                in_single = false;
            }
        } else {
            match ch {
                '"' => in_double = true,
                '\'' => in_single = true,
                '#' => return &line[..idx],
                _ => {}
            }
        }
    }
    line
}

/// Extracts `[colors]` entries from a `tgrs` `theme.toml` string (zero-dep parser).
pub fn parse_tgrs_theme_colors(theme_toml: &str) -> BTreeMap<String, String> {
    let theme_toml = theme_toml.strip_prefix('\u{feff}').unwrap_or(theme_toml);
    let mut colors = BTreeMap::new();
    let mut in_colors = false;
    for raw_line in theme_toml.lines() {
        let trimmed = strip_toml_comment(raw_line).trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            in_colors = trimmed == "[colors]";
            continue;
        }
        if !in_colors {
            continue;
        }
        let Some((lhs, rhs)) = trimmed.split_once('=') else {
            continue;
        };
        let key = lhs.trim().trim_matches('"').trim_matches('\'');
        // Extract first quoted string on RHS.
        let rhs = rhs.trim();
        let val = if let Some(rest) = rhs.strip_prefix('"') {
            rest.split('"').next().unwrap_or("")
        } else if let Some(rest) = rhs.strip_prefix('\'') {
            rest.split('\'').next().unwrap_or("")
        } else {
            rhs.split_whitespace().next().unwrap_or("")
        };
        if let Some(hex) = normalize_hex_color(val) {
            colors.insert(key.to_owned(), hex);
        }
    }
    colors
}

/// Converts a `tgrs` `theme.toml` string into a `.tdesktop-palette` string.
pub fn theme_toml_to_tdesktop_palette(theme_toml: &str) -> String {
    let tgrs_colors = parse_tgrs_theme_colors(theme_toml);
    let mut palette = Palette::default();
    for &(tgrs_key, td_keys) in TOKEN_MAP {
        if let Some(hex) = tgrs_colors.get(tgrs_key)
            && let Some(&primary_td_key) = td_keys.first()
        {
            palette
                .colors
                .insert(primary_td_key.to_owned(), hex.clone());
        }
    }
    serialize_palette(&palette)
}

/// Exports a `tgrs` `theme.toml` string (and optional wallpaper) to a `.tdesktop-theme` ZIP byte buffer.
pub fn export_theme_toml_to_tdesktop_zip(
    theme_toml: &str,
    wallpaper: Option<ThemeWallpaper>,
) -> Result<Vec<u8>, ThemeError> {
    let colors_palette = theme_toml_to_tdesktop_palette(theme_toml);
    write_tdesktop_theme(&TdesktopThemeArchive {
        colors_palette,
        wallpaper,
    })
}

#[cfg(test)]
mod tests;
