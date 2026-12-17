//! Combined GUI theme token bundle.

use std::borrow::Cow;

use xilem::masonry::parley::{FontFamily, FontFamilyName, GenericFamily};

use super::{palette::Palette, spacing::Spacing, typography::Typography};

/// Complete visual theme passed into `tgrs-xilem-ui` views.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    /// Color palette.
    pub palette: Palette,
    /// Spacing scale.
    pub spacing: Spacing,
    /// Font size scale.
    pub typography: Typography,
    /// Configured system font family name (never bundled with the binary).
    pub font_family_name: &'static str,
    /// Whether circular avatars are shown.
    pub show_avatars: bool,
    /// Maximum width for inline media previews.
    pub inline_media_max_width: f64,
}

impl Default for Theme {
    fn default() -> Self {
        Self::new(14.0, false, true, 420.0)
    }
}

impl Theme {
    /// Builds a theme from `[gui]` settings values.
    pub fn new(
        font_size: f32,
        compact_mode: bool,
        show_avatars: bool,
        inline_media_max_width: f64,
    ) -> Self {
        Self {
            palette: Palette::night(),
            spacing: Spacing::new(compact_mode),
            typography: Typography::from_base(font_size),
            font_family_name: "sans-serif",
            show_avatars,
            inline_media_max_width,
        }
    }

    /// Sets the configured system font family name from `[gui].font_family`.
    pub const fn with_font_family(mut self, font_family_name: &'static str) -> Self {
        self.font_family_name = font_family_name;
        self
    }

    /// Resolves `font_family_name` into a Parley [`FontFamily`] without bundling fonts.
    pub fn font_family(self) -> FontFamily<'static> {
        resolve_font_family(self.font_family_name)
    }
}

/// Parses a `[gui].font_family` string into a Parley [`FontFamily`].
pub fn resolve_font_family(name: &'static str) -> FontFamily<'static> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("sans-serif") {
        FontFamily::Single(FontFamilyName::Generic(GenericFamily::SansSerif))
    } else if trimmed.eq_ignore_ascii_case("system-ui") {
        FontFamily::Single(FontFamilyName::Generic(GenericFamily::SystemUi))
    } else if trimmed.eq_ignore_ascii_case("serif") {
        FontFamily::Single(FontFamilyName::Generic(GenericFamily::Serif))
    } else if trimmed.eq_ignore_ascii_case("monospace") {
        FontFamily::Single(FontFamilyName::Generic(GenericFamily::Monospace))
    } else {
        FontFamily::Single(FontFamilyName::Named(Cow::Borrowed(trimmed)))
    }
}

#[cfg(test)]
mod tests;
