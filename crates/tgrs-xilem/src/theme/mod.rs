//! The design system's theme, from the shared one.

use std::{collections::HashMap, sync::Arc};

use tgrs_app::theme::{Theme as Shared, controls::Control, fonts::Element, forms::Fields};
use tgrs_assets::{Icon, fonts::Fonts};
use tgrs_xilem_ui::{
    icons::Icons,
    tokens::{
        Controls, Face, Faces, Form, Palette, Spacing, Style, Theme, Typography,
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

/// The look `theme` gives the app. What is drawn from now on names its fonts.
pub fn look(theme: &Shared) -> Look {
    let mut fonts = Fonts::load(&theme.fonts.family, &theme.fonts.fallback);
    let theme = self::theme(theme, &mut fonts);
    let (scripts, math) = fonts.others();
    let mut families = fonts.families();
    families.extend(math);
    install_fonts(&families);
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
        palette: Palette::new(|name| tokens.color(name)),
        spacing: Spacing::new(|name| tokens.size(name)),
        typography: Typography::new(|name| tokens.size(name)),
        faces: Faces::new(|name| faces[name]),
        controls: Controls::new(|name| style(theme, name)),
        form: Form {
            underlined: theme.forms.fields == Fields::Underlined,
            text_size: theme.forms.text_size,
        },
        icons: Icons {
            back: Icon::Back.svg(),
            close: Icon::Close.svg(),
            link: Icon::Link.svg(),
            pin: Icon::Pin.svg(),
            more: Icon::MoreHorizontal.svg(),
            check: Icon::Check.svg(),
            check_double: Icon::CheckDouble.svg(),
            star: Icon::Star.svg(),
            circle: Icon::Circle.svg(),
        },
        show_avatars: theme.chat.avatars,
        bubble_tails: theme.chat.bubble_tails,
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
