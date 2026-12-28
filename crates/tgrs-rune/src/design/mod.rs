//! Fills the design system in with the theme, the icons and the system's fonts.

use rune::Tx;
use tgrs_app::theme::Theme;
use tgrs_assets::{Icon, fonts::Fonts};
use tgrs_rune_ui::{
    icons::install_icons,
    tokens::{NightPalette, Size},
};

/// Draws with the colors and sizes of `theme` from now on.
pub fn install(theme: &Theme) {
    let tokens = &theme.tokens;
    NightPalette::install(|name| tokens.color(name));
    Size::install(|name| tokens.size(name));
    install_icons(Icon::ALL.iter().map(|icon| (icon.path(), icon.svg())));
}

/// The fonts of a theme. Rune looks for no others.
#[derive(Debug, Clone, Default)]
pub struct Families {
    /// The files: they are used until the program ends, and stay mapped into memory as long.
    pub files: Vec<&'static [u8]>,
    /// For text, and for what the first lacks.
    text: Vec<String>,
    /// For code.
    code: String,
    /// For emoji.
    emoji: Option<String>,
}

impl Families {
    /// Those `theme` asks for; of what `before` has, no file is mapped again.
    pub fn new(theme: &Theme, before: &Self) -> Self {
        let mut fonts = Fonts::load(&theme.fonts.family, &theme.fonts.fallback);
        let mut files = before.files.clone();
        for file in fonts.files() {
            let bytes: &[u8] = (*file).as_ref();
            if !files.contains(&bytes) {
                files.push((**Box::leak(Box::new(file))).as_ref());
            }
        }
        Self {
            files,
            text: fonts.families(),
            code: fonts.code().unwrap_or_default(),
            emoji: fonts.emoji(),
        }
    }

    /// Writes with these from the next frame on.
    pub fn show(&self, tx: &mut Tx) {
        for file in &self.files {
            tx.add_static_font(file);
        }
        let text = self.text.join(", ");
        tx.set_font_families(&text, format!("{}, {text}", self.code));
        tx.set_emoji_family(self.emoji.as_deref());
    }
}
