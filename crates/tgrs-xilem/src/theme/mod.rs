//! The design system's theme, from the shared one.

use std::{collections::HashMap, sync::Arc};

use tgrs_app::theme::{Theme as Shared, fonts::Element};
use tgrs_assets::{Icon, fonts::Fonts};
use tgrs_xilem_ui::{
    icons::Icons,
    tokens::{
        Face, Faces, Palette, Spacing, Theme, Typography, default_properties,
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
    let theme = self::theme(theme, &mut fonts);
    install_fonts(&fonts.families());
    Look {
        theme,
        properties: Arc::new(default_properties(theme)),
        fonts: font_context(fonts.files()),
    }
}

/// The design system's theme for `theme`, with the system's `fonts`.
fn theme(theme: &Shared, fonts: &mut Fonts) -> Theme {
    let tokens = &theme.tokens;
    let faces: HashMap<&str, Face> = Element::ALL
        .iter()
        .map(|element| {
            let font = theme.fonts.get(*element);
            let own = font.family.as_deref().and_then(|name| fonts.find(name));
            let family = match element {
                Element::Code => own.or_else(|| fonts.code()),
                _ => own,
            };
            let face = Face::new(family.as_deref(), font.size, font.bold);
            (element.name(), face)
        })
        .collect();
    Theme {
        palette: Palette::new(|name| tokens.color(name)),
        spacing: Spacing::new(|name| tokens.size(name)),
        typography: Typography::new(|name| tokens.size(name)),
        faces: Faces::new(|name| faces[name]),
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
