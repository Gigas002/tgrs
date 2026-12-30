//! Backend-neutral Telegram Cloud Themes and Cloud Theme Editor drafts (`#75`).

/// One Telegram Cloud Theme returned by `account.getThemes`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CloudTheme {
    /// Theme identifier.
    pub id: i64,
    /// Access hash required for `installTheme` / `updateTheme` / `saveTheme`.
    pub access_hash: i64,
    /// Shareable slug (`https://t.me/addtheme/<slug>`).
    pub slug: String,
    /// Display title.
    pub title: String,
    /// Primary accent color (`0x00RRGGBB`).
    pub accent_color: u32,
    /// True if built-in Telegram default theme.
    pub is_default: bool,
    /// True if based on Night/Dark base theme.
    pub is_dark: bool,
}

/// Editable draft for creating or updating a Telegram Cloud Theme (`account.createTheme` / `updateTheme`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudThemeDraft {
    /// Theme title.
    pub title: String,
    /// Accent color (`0x00RRGGBB`).
    pub accent_color: u32,
    /// Outgoing message bubble accent color (`0x00RRGGBB`).
    pub out_color: u32,
    /// True for Night base theme, false for Day base theme.
    pub is_dark: bool,
}

/// Formats `0x00RRGGBB` as `#rrggbb`.
pub fn format_rgb_hex(rgb: u32) -> String {
    format!("#{:06x}", rgb & 0x00ff_ffff)
}

fn parse_rgb_hex(token: &str) -> Option<u32> {
    let hex = token.trim().strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(hex, 16).ok()
}

/// Parses `"Title #accent [#out] [light|dark]"` into a [`CloudThemeDraft`].
pub fn parse_cloud_theme_draft(input: &str) -> Option<CloudThemeDraft> {
    let tokens: Vec<&str> = input.split_whitespace().collect();
    if tokens.len() < 2 {
        return None;
    }
    let mut is_dark = true;
    let mut hex_colors = Vec::new();
    let mut title_parts = Vec::new();
    for &tok in &tokens {
        if let Some(rgb) = parse_rgb_hex(tok) {
            hex_colors.push(rgb);
        } else if !hex_colors.is_empty()
            && (tok.eq_ignore_ascii_case("light") || tok.eq_ignore_ascii_case("day"))
        {
            is_dark = false;
        } else if !hex_colors.is_empty()
            && (tok.eq_ignore_ascii_case("dark") || tok.eq_ignore_ascii_case("night"))
        {
            is_dark = true;
        } else {
            title_parts.push(tok);
        }
    }
    let title = title_parts.join(" ");
    let accent_color = *hex_colors.first()?;
    if title.is_empty() {
        return None;
    }
    let out_color = hex_colors.get(1).copied().unwrap_or(accent_color);
    Some(CloudThemeDraft {
        title,
        accent_color,
        out_color,
        is_dark,
    })
}

#[cfg(test)]
mod tests;
