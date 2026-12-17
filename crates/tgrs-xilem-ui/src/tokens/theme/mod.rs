//! Combined GUI theme token bundle.

use super::{palette::Palette, spacing::Spacing, typography::Typography};

/// Complete visual theme passed into `tgrs-gui-ui` views.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    /// Color palette.
    pub palette: Palette,
    /// Spacing scale.
    pub spacing: Spacing,
    /// Font size scale.
    pub typography: Typography,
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
            show_avatars,
            inline_media_max_width,
        }
    }
}

#[cfg(test)]
mod tests;
