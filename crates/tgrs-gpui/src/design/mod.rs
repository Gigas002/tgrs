//! Fills the design system in with the theme, the icons and the system's fonts.

use std::collections::HashMap;

use gpui::{App, Pixels, SvgRenderer, Window, px, rgba};
use tgrs_app::theme::{
    self, Theme,
    fonts::Element,
    forms::Fields,
    motion::{Press, Spinner},
};
use tgrs_assets::{Icon, fonts::Fonts};
use tgrs_gpui_ui::{
    icons::install_icons,
    tokens::{
        Control, Face, Form, Motion, NightPalette, Size, Style, Typeface, install_fallback,
        install_theme,
    },
};

use self::emoji::install_emoji;

mod emoji;

#[cfg(test)]
mod tests;

/// The size of a message's text in rems (`text_sm`).
const BODY_REMS: f32 = 0.875;

/// The colors, sizes, fonts, control styles, form fields and motion of `theme` from now on.
fn install_tokens(theme: &Theme, fonts: &mut Fonts) {
    let tokens = &theme.tokens;
    NightPalette::install(|name| tokens.color(name));
    let peers = theme.chat.peer_colors;
    NightPalette::install_peers(|name| tokens.color(name), peers.numbers());
    Size::install(|name| tokens.size(name));
    let faces: HashMap<&str, Face> = Element::ALL
        .iter()
        .map(|element| {
            let font = theme.fonts.get(*element);
            let own = font.family.as_deref().and_then(|name| fonts.find(name));
            let family = match element {
                Element::Code => own.or_else(|| fonts.code()),
                _ => own,
            };
            (element.name(), Face::new(family, font.size, font.bold))
        })
        .collect();
    Typeface::install(|name| faces[name].clone());
    Control::install(|name| {
        let control = theme::controls::Control::ALL.iter();
        let control = control.copied().find(|control| control.name() == name);
        let style = theme
            .controls
            .get(control.expect("the controls have the same names"));
        Style {
            radius: style.radius.map(px),
            padding: style.padding.map(|sides| sides.map(px)),
            background: style.background.map(rgba),
            foreground: style.foreground.map(rgba),
            hover: style.hover.map(rgba),
            border: style.border.map(rgba),
            border_width: style.border_width.map(px),
        }
    });
    let form = Form {
        underlined: theme.forms.fields == Fields::Underlined,
        text_size: theme.forms.text_size.map(px),
    };
    form.install();
    let motion = Motion {
        breathing_spinner: theme.motion.spinner == Spinner::Breathing,
        rippling: theme.motion.press == Press::Ripple,
    };
    motion.install();
}

/// The icons of `theme` from now on; `renderer` tells which can be drawn.
fn install_drawings(theme: &Theme, renderer: &SvgRenderer) {
    let icons = Icon::ALL
        .iter()
        .map(|icon| (icon.path(), theme.icons.svg(*icon)));
    install_icons(icons, |svg| renderer.parse_svg(svg.as_bytes()).is_ok());
}

/// Draws with `theme` from now on. Has to run after `gpui_component::init`.
pub fn install(theme: &Theme, cx: &mut App) {
    let mut fonts = Fonts::load(&theme.fonts.family, &theme.fonts.fallback);
    install_tokens(theme, &mut fonts);
    install_drawings(theme, &cx.svg_renderer());
    install_emoji(&mut fonts, cx);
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
