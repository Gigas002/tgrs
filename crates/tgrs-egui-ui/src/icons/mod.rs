//! The icons: SVGs drawn in any color.

use std::{
    collections::HashMap,
    sync::{Arc, OnceLock},
};

use egui::{Color32, Image, ImageSource, Vec2, load::Bytes};

static ICONS: OnceLock<HashMap<&'static str, Arc<[u8]>>> = OnceLock::new();

/// Takes the icons: a path like `icons/send.svg` and the SVG of each. Has to run before any
/// is drawn; only the first call counts.
pub fn install_icons(icons: impl IntoIterator<Item = (&'static str, &'static str)>) {
    ICONS.get_or_init(|| {
        icons
            .into_iter()
            .map(|(path, svg)| {
                // egui multiplies a picture's colors with the tint
                let white = svg.replace("currentColor", "#fff");
                (path, Arc::from(white.into_bytes()))
            })
            .collect()
    });
}

/// `path`'s SVG in `color`; nothing when there is none.
pub fn icon(path: &'static str, size: f32, color: Color32) -> Image<'static> {
    let svg = ICONS.get().and_then(|icons| icons.get(path)).cloned();
    Image::new(ImageSource::Bytes {
        uri: format!("bytes://{path}").into(),
        bytes: Bytes::Shared(svg.unwrap_or_default()),
    })
    .fit_to_exact_size(Vec2::splat(size))
    .tint(color)
}

/// What a button with only this icon is called for screen readers: `send` for
/// `icons/send.svg`.
pub(crate) fn name(path: &str) -> &str {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.strip_suffix(".svg").unwrap_or(file)
}
