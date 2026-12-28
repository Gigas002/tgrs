//! Pictures from files, fitted into a box.

use std::path::Path;

use egui::{
    Color32, Image, ImageSource, Rect, TextureOptions, Ui, UiBuilder, Vec2, load::TexturePoll,
    pos2, vec2,
};

/// The picture in the file at `path`.
pub fn file(path: &Path) -> ImageSource<'static> {
    ImageSource::Uri(uri(path).into())
}

/// What egui calls the file at `path`, for forgetting it.
pub fn uri(path: &Path) -> String {
    format!("file://{}", path.display())
}

/// The part of a picture of size `picture` that fills `area` without stretching, in
/// fractions of the picture.
fn cover_part(picture: Vec2, area: Vec2) -> Rect {
    if picture.min_elem() <= 0.0 || area.min_elem() <= 0.0 {
        return Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    }
    let scale = (area / picture).max_elem();
    let part = area / (picture * scale);
    Rect::from_center_size(pos2(0.5, 0.5), part)
}

/// How a picture fills a space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// All of the space, cutting off what is too much.
    Cover,
    /// All of the picture is seen.
    Contain,
    /// All of the space, distorted.
    Stretch,
    /// As big as it is, again and again.
    Tile,
    /// As big as it is, in the middle.
    Center,
}

/// Where a picture of size `picture` is drawn to fill `area`, and which part of it, in
/// fractions of the picture: more than 1 for more than one of it.
fn placed(picture: Vec2, area: Rect, fit: Fit) -> (Rect, Rect) {
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let middle = |size| (Rect::from_center_size(area.center(), size), whole);
    match fit {
        Fit::Cover => (area, cover_part(picture, area.size())),
        Fit::Contain => middle(picture * (area.size() / picture).min_elem()),
        Fit::Stretch => (area, whole),
        Fit::Tile => (
            area,
            Rect::from_min_size(pos2(0.0, 0.0), area.size() / picture),
        ),
        Fit::Center => middle(picture),
    }
}

/// Draws the picture behind what is drawn in `area` later, `opacity` of it seen. Nothing
/// until it is loaded.
pub fn paint_background(
    ui: &mut Ui,
    area: Rect,
    source: ImageSource<'static>,
    fit: Fit,
    opacity: f32,
) {
    let image = Image::new(source)
        .show_loading_spinner(false)
        .texture_options(TextureOptions::LINEAR_REPEAT)
        .tint(Color32::WHITE.gamma_multiply(opacity));
    let loaded = image.load_for_size(ui.ctx(), area.size()).ok();
    let size = loaded.and_then(|poll| match poll {
        TexturePoll::Ready { texture } => Some(texture.size),
        TexturePoll::Pending { .. } => None,
    });
    let Some(size) = size.filter(|size| size.min_elem() > 0.0 && area.is_positive()) else {
        return;
    };
    let (at, part) = placed(size, area, fit);
    let mut ui = ui.new_child(UiBuilder::new().max_rect(area));
    ui.shrink_clip_rect(area);
    image.uv(part).paint_at(&ui, at);
}

/// Fills `rect` with the picture, cutting off what doesn't fit.
pub fn paint_cover(ui: &Ui, rect: Rect, source: ImageSource<'static>, radius: f32) {
    let image = Image::new(source).show_loading_spinner(false);
    let size = image
        .load_for_size(ui.ctx(), rect.size())
        .ok()
        .and_then(|poll| poll.size());
    let part = cover_part(size.unwrap_or(rect.size()), rect.size());
    image.uv(part).corner_radius(radius).paint_at(ui, rect);
}

/// Shows the whole picture in the middle of `rect`.
pub fn paint_contain(ui: &Ui, rect: Rect, source: ImageSource<'static>, radius: f32) {
    let image = Image::new(source).show_loading_spinner(false);
    let size = image
        .load_for_size(ui.ctx(), rect.size())
        .ok()
        .and_then(|poll| poll.size())
        .filter(|size| size.min_elem() > 0.0)
        .unwrap_or(rect.size());
    let shown = size * (rect.size() / size).min_elem();
    let rect = Rect::from_center_size(rect.center(), vec2(shown.x, shown.y));
    image.corner_radius(radius).paint_at(ui, rect);
}

#[cfg(test)]
mod tests;
