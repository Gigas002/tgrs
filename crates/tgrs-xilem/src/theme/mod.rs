//! The design system's theme and icons, from the shared theme.

use std::{collections::HashMap, sync::Arc};

use tgrs_app::theme::{
    Theme as Shared,
    controls::Control,
    fonts::Element,
    forms::Fields,
    motion::{Notices, Press, Spinner},
};
use tgrs_assets::{Icon, fonts::Fonts};
use tgrs_xilem_ui::{
    icons::{Icons, install_icons},
    tokens::{
        Controls, Face, Faces, Form, Motion, Palette, Spacing, Style, Theme, Typography,
        default_properties,
        font::{font_context, install_fonts},
    },
};
use xilem::{
    Color,
    masonry::{core::DefaultProperties, parley::FontContext},
};

/// What a theme makes of the app.
pub struct Look {
    /// What the views are given.
    pub theme: Theme,
    /// How Masonry's widgets look.
    pub properties: Arc<DefaultProperties>,
    /// The fonts text is drawn with.
    pub fonts: FontContext,
}

/// The look `shared` gives the app. What is drawn from now on names its fonts and has
/// its icons.
pub fn look(shared: &Shared) -> Look {
    let mut fonts = Fonts::load(&shared.fonts.family, &shared.fonts.fallback);
    let theme = self::theme(shared, &mut fonts);
    let (scripts, math) = fonts.others();
    let mut families = fonts.families();
    families.extend(math);
    install_fonts(&families);
    let icons = Icon::ALL.iter();
    install_icons(icons.map(|icon| (icon.path(), shared.icons.svg(*icon))));
    Look {
        theme,
        properties: Arc::new(default_properties(theme)),
        fonts: font_context(fonts.files(), &scripts),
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
        palette: Palette::new(|name| tokens.color(name), theme.chat.peer_colors.numbers()),
        spacing: Spacing::new(|name| tokens.size(name)),
        typography: Typography::new(|name| tokens.size(name)),
        faces: Faces::new(|name| faces[name]),
        controls: Controls::new(|name| style(theme, name)),
        form: Form {
            underlined: theme.forms.fields == Fields::Underlined,
            text_size: theme.forms.text_size,
        },
        icons: Icons {
            back: Icon::Back.path(),
            close: Icon::Close.path(),
            check: Icon::Check.path(),
        },
        motion: Motion {
            still: false,
            breathing_spinner: theme.motion.spinner == Spinner::Breathing,
            fading_notices: theme.motion.notices == Notices::Fade,
            rippling: theme.motion.press == Press::Ripple,
        },
        show_avatars: theme.chat.avatars,
        in_selected: false,
    }
}

/// What `theme` sets for the control called `name`.
fn style(theme: &Shared, name: &str) -> Style {
    let mut controls = Control::ALL.iter().copied();
    let control = controls.find(|control| control.name() == name);
    let style = theme
        .controls
        .get(control.expect("the controls have the same names"));
    let color = |color: u32| {
        let [r, g, b, a] = color.to_be_bytes();
        Color::from_rgba8(r, g, b, a)
    };
    Style {
        radius: style.radius.map(f64::from),
        padding: style.padding.map(|sides| sides.map(f64::from)),
        background: style.background.map(color),
        foreground: style.foreground.map(color),
        hover: style.hover.map(color),
        border: style.border.map(color),
        border_width: style.border_width.map(f64::from),
    }
}

#[cfg(test)]
mod tests;
