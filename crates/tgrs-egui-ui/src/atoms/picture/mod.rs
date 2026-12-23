//! Pictures from files, fitted into a box.

use std::path::Path;

use egui::{Image, ImageSource, Rect, Ui, Vec2, pos2, vec2};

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
