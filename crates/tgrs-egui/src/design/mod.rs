//! Fills the design system in with the theme, the icons and the system's fonts.

use egui::Context;
use tgrs_app::theme::Theme;
use tgrs_assets::{
    Icon,
    fonts::{FontFile, Fonts},
};
use tgrs_egui_ui::{
    icons::install_icons,
    tokens::{self, NightPalette, Size, install_style},
};

/// Draws with the colors and sizes of `theme` from now on.
pub fn install(ctx: &Context, theme: &Theme) {
    let tokens = &theme.tokens;
    NightPalette::install(|name| tokens.color(name));
    Size::install(|name| tokens.size(name));
    install_icons(Icon::ALL.iter().map(|icon| (icon.path(), icon.svg())));
    install_style(ctx);
}

/// The fonts `theme` asks for.
pub fn fonts(theme: &Theme) -> tokens::Fonts {
    let mut fonts = Fonts::load(&theme.fonts.family, &theme.fonts.fallback);
    let (text, code) = (fonts.text(), fonts.code());
    let rest: Vec<_> = fonts.families().into_iter().skip(1).collect();
    let mut font = |family: &str, bold| fonts.font(family, bold).map(font_file);
    tokens::Fonts {
        text: text.as_deref().and_then(|family| font(family, false)),
        bold: text.as_deref().and_then(|family| font(family, true)),
        code: code.as_deref().and_then(|family| font(family, false)),
        fallback: rest
            .iter()
            .filter_map(|family| font(family, false))
            .collect(),
    }
}

/// Whether `a` and `b` are drawn with the same fonts: finding them takes a while.
pub fn same_fonts(a: &Theme, b: &Theme) -> bool {
    a.fonts.family == b.fonts.family && a.fonts.fallback == b.fonts.fallback
}

fn font_file(file: FontFile) -> tokens::FontFile {
    tokens::FontFile {
        data: file.data,
        index: file.index,
        axes: file.axes,
    }
}
