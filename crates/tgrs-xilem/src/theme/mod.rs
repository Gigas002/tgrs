//! The design system's theme, from the shared one.

use std::sync::Arc;

use tgrs_app::theme::Theme as Shared;
use tgrs_assets::{Icon, fonts::Fonts};
use tgrs_xilem_ui::{
    icons::Icons,
    tokens::{
        Palette, Spacing, Theme, Typography, default_properties,
        font::{font_context, install_fonts},
    },
};
use xilem::masonry::{core::DefaultProperties, parley::FontContext};

/// What a theme makes of the app.
pub struct Look {
    /// What the views are given.
    pub theme: Theme,
    /// How Masonry's widgets look.
    pub properties: Arc<DefaultProperties>,
    /// The fonts text is drawn with.
    pub fonts: FontContext,
}

/// The look `theme` gives the app. What is drawn from now on names its fonts.
pub fn look(theme: &Shared) -> Look {
    let mut fonts = Fonts::load(&theme.fonts.family, &theme.fonts.fallback);
    install_fonts(&fonts.families(), &fonts.code().unwrap_or_default());
    let theme = self::theme(theme);
    Look {
        theme,
        properties: Arc::new(default_properties(theme)),
        fonts: font_context(fonts.files()),
    }
}

/// The design system's theme for `theme`.
fn theme(theme: &Shared) -> Theme {
    let tokens = &theme.tokens;
    Theme {
        palette: Palette::new(|name| tokens.color(name)),
        spacing: Spacing::new(|name| tokens.size(name)),
        typography: Typography::new(|name| tokens.size(name)),
        icons: Icons {
            close: Icon::Close.svg(),
            link: Icon::Link.svg(),
            pin: Icon::Pin.svg(),
            more: Icon::MoreHorizontal.svg(),
            check: Icon::Check.svg(),
            circle: Icon::Circle.svg(),
        },
        show_avatars: theme.chat.avatars,
        inline_media_max_width: f64::from(theme.chat.media_max_width),
    }
}

#[cfg(test)]
mod tests;
