//! Fills the design system in with the theme and the system's fonts.

use gpui::{App, Pixels, Window, px};
use tgrs_app::theme::Theme;
use tgrs_assets::fonts::Fonts;
use tgrs_gpui_ui::tokens::{NightPalette, Space, install_fallback, install_theme};

#[cfg(test)]
mod tests;

/// The size of a message's text in rems (`text_sm`).
const BODY_REMS: f32 = 0.875;

/// The colors and sizes of `theme` from now on.
fn install_tokens(theme: &Theme) {
    let tokens = &theme.tokens;
    NightPalette::install(|name| tokens.color(name));
    Space::install(|name| tokens.size(name));
}

/// Draws with `theme` from now on. Has to run after `gpui_component::init`.
pub fn install(theme: &Theme, cx: &mut App) {
    install_tokens(theme);
    let mut fonts = Fonts::load(&theme.fonts.family, &theme.fonts.fallback);
    install_fallback(fonts.families().into_iter().skip(1).collect());
    install_theme(
        fonts.text().unwrap_or_default(),
        fonts.code().unwrap_or_default(),
        f32::from(rem_size(theme)),
        cx,
    );
}

/// Makes what `window` sizes in rems, such as text, follow the font size of `theme`.
pub fn install_rems(theme: &Theme, window: &mut Window) {
    window.set_rem_size(rem_size(theme));
}

fn rem_size(theme: &Theme) -> Pixels {
    px(theme.tokens.size("text.body") / BODY_REMS)
}
