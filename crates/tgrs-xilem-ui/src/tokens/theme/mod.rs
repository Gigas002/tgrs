//! Combined GUI theme token bundle.

use std::borrow::Cow;

use xilem::masonry::parley::{FontFamily, FontFamilyName, GenericFamily};

use super::{palette::Palette, spacing::Spacing, typography::Typography};
use crate::icons::Icons;

/// Complete visual theme passed into `tgrs-xilem-ui` views.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    /// Color palette.
    pub palette: Palette,
    /// Spacing scale.
    pub spacing: Spacing,
    /// Font size scale.
    pub typography: Typography,
    /// The icons the design system draws by itself.
    pub icons: Icons,
    /// Configured system font family name (never bundled with the binary).
    pub font_family_name: &'static str,
    /// Whether circular avatars are shown.
    pub show_avatars: bool,
    /// Maximum width for inline media previews.
    pub inline_media_max_width: f64,
}

impl Theme {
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
