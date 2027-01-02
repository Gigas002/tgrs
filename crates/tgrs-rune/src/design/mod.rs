//! Fills the design system in with the theme, the icons and the system's fonts.

use std::collections::HashMap;

use rune::Tx;
use tgrs_app::theme::{
    self, Theme,
    fonts::Element,
    forms::Fields,
    motion::{Chat, Notices, Press, Spinner},
};
use tgrs_assets::{Icon, fonts::Fonts};
use tgrs_rune_ui::{
    icons::install_icons,
    tokens::{Control, Font, Form, Motion, NightPalette, Size, Style, Typeface, rgba},
};

/// Draws with the colors, sizes and fonts of `theme` from now on; without its `families`,
/// every element has the app's.
pub fn install(theme: &Theme, families: Option<&Families>) {
    if let Some(families) = families {
        rune::text::set_system_fonts(families.any_other);
    }
    let tokens = &theme.tokens;
    NightPalette::install(|name| tokens.color(name));
    let peers = theme.chat.peer_colors;
    NightPalette::install_peers(|name| tokens.color(name), peers.numbers());
    Size::install(|name| tokens.size(name));
    Typeface::install(|name| {
        let element = Element::ALL.iter().find(|element| element.name() == name);
        let font = theme
            .fonts
            .get(*element.expect("the elements have the same names"));
        Font {
            family: font
                .family
                .as_ref()
                .and_then(|name| families?.own.get(name).cloned()),
            size: font.size,
            bold: font.bold,
        }
    });
    Control::install(|name| {
        let control = theme::controls::Control::ALL.iter();
        let control = control.copied().find(|control| control.name() == name);
        let style = theme
            .controls
            .get(control.expect("the controls have the same names"));
        let color = |color: Option<u32>| color.map(rgba);
        Style {
            radius: style.radius,
            padding: style.padding,
            background: color(style.background),
            foreground: color(style.foreground),
            hover: color(style.hover),
            border: color(style.border),
            border_width: style.border_width,
        }
    });
    let form = Form {
        underlined: theme.forms.fields == Fields::Underlined,
        text_size: theme.forms.text_size,
    };
    form.install();
    let motion = Motion {
        breathing_spinner: theme.motion.spinner == Spinner::Breathing,
        fading_notices: theme.motion.notices == Notices::Fade,
        sliding_chat: theme.motion.chat == Chat::Slide,
        rippling: theme.motion.press == Press::Ripple,
    };
    motion.install();
    install_icons(
        Icon::ALL
            .iter()
            .map(|icon| (icon.path(), theme.icons.svg(*icon))),
    );
}

/// The fonts of a theme.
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
    /// What the system calls those that single elements have.
    own: HashMap<String, String>,
    /// Rune looks for others of the system for what these lack.
    any_other: bool,
}

impl Families {
    /// Those `theme` asks for; of what `before` has, no file is mapped again.
    pub fn new(theme: &Theme, before: &Self) -> Self {
        let mut fonts = Fonts::load(&theme.fonts.family, &theme.fonts.fallback);
        let own: HashMap<String, String> = theme
            .fonts
            .families()
            .into_iter()
            .filter_map(|name| Some((name.to_owned(), fonts.find(name)?)))
            .collect();
        let code = theme.fonts.get(Element::Code).family.as_ref();
        let code = code.and_then(|name| own.get(name).cloned());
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
            code: code.or_else(|| fonts.code()).unwrap_or_default(),
            emoji: fonts.emoji(),
            own,
            any_other: fonts.any_other(),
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

#[cfg(test)]
mod tests;
