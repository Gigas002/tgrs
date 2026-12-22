//! The icons: SVGs drawn in any color.

use std::{collections::HashMap, sync::OnceLock};

use rune::{Color, El, OwnedIcon, el};

static ICONS: OnceLock<HashMap<&'static str, OwnedIcon>> = OnceLock::new();

/// Takes the icons: a path like `icons/send.svg` and the SVG of each. Has to run before any
/// is drawn; only the first call counts.
pub fn install_icons(icons: impl IntoIterator<Item = (&'static str, &'static str)>) {
    ICONS.get_or_init(|| {
        icons
            .into_iter()
            .map(|(path, svg)| (path, OwnedIcon::from_parts(path, 0.0, svg)))
            .collect()
    });
}

/// `path`'s SVG in `color`; an empty square when there is none.
pub fn icon(path: &str, size: f32, color: Color) -> El {
    match ICONS.get().and_then(|icons| icons.get(path)) {
        Some(svg) => rune::icon(svg.clone(), size).color(color).a11y_hidden(),
        None => el().size(size, size),
    }
}

/// What a button with only this icon is called for screen readers: `send` for
/// `icons/send.svg`.
pub(crate) fn name(path: &str) -> &str {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.strip_suffix(".svg").unwrap_or(file)
}
