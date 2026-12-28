//! The design system's theme, from the shared one.

use tgrs_app::theme::Theme as Shared;
use tgrs_assets::Icon;
use tgrs_xilem_ui::{
    icons::Icons,
    tokens::{Palette, Spacing, Theme, Typography},
};

/// The design system's theme for `theme`.
pub fn theme(theme: &Shared) -> Theme {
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
