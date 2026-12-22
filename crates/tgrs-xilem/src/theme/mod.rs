//! The design system's theme, from the shared tokens and the `[gui]` settings.

use tgrs_app::{
    assets::{Icon, Tokens},
    settings::Gui,
};
use tgrs_xilem_ui::{
    icons::Icons,
    tokens::{Palette, Spacing, Theme, Typography},
};

/// The theme `gui` asks for.
pub fn theme(gui: &Gui) -> Theme {
    let tokens = Tokens::new(gui);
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
        show_avatars: gui.show_avatars,
        inline_media_max_width: gui.inline_media_max_width,
    }
}

#[cfg(test)]
mod tests;
