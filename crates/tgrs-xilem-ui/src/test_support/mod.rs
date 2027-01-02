//! What the tests draw with.

use xilem::{
    Blob,
    masonry::{
        core::BrushIndex,
        parley::{FontContext, LayoutContext},
    },
};

use crate::{
    icons::Icons,
    tokens::{
        Controls, Face, Faces, Form, Motion, Palette, Spacing, Style, Theme, Typography,
        font::{DOTS_FILE, font_context},
    },
};

/// A theme in which nothing has a color or a size of its own.
pub(crate) fn theme() -> Theme {
    Theme {
        palette: Palette::new(|_| 0xff, &[1]),
        spacing: Spacing::new(|_| 8.0),
        typography: Typography::new(|_| 14.0),
        faces: Faces::new(|_| Face::new(None, 14.0, false)),
        controls: Controls::new(|_| Style::default()),
        form: Form::default(),
        icons: Icons {
            back: "",
            close: "",
            check: "",
        },
        motion: Motion::default(),
        show_avatars: true,
        in_selected: false,
    }
}

/// A font in which all letters are dots, as wide as each other, and what is shaped with it.
pub(crate) fn dots(size: f32) -> (Face, FontContext, LayoutContext<BrushIndex>) {
    let mut fonts = font_context(Vec::new(), &[]);
    let file = Blob::new(std::sync::Arc::new(DOTS_FILE));
    fonts.collection.register_fonts(file, None);
    let face = Face::new(Some("tgrs Dots"), size, false);
    (face, fonts, LayoutContext::new())
}
