//! The round picture of a person or a chat.

use std::path::Path;

use egui::{Align2, Color32, Rect, Response, Sense, Stroke, Ui, Vec2};

use super::{label::bold_font, picture};
use crate::{icons::icon, tokens::NightPalette};

/// Radius of the dot of someone online.
const DOT: f32 = 5.5;

/// What the circle shows.
#[derive(Debug, Clone, Copy)]
pub enum Face<'a> {
    /// Initials, or another short text.
    Text(&'a str),
    /// The picture in this file.
    File(&'a Path),
    /// The SVG at this path, in this color.
    Icon(&'static str, Color32),
}

/// An avatar.
#[derive(Debug, Clone, Copy)]
pub struct Avatar<'a> {
    /// What it shows.
    pub face: Face<'a>,
    /// The circle's color.
    pub color: Color32,
    /// It has the dot of someone online.
    pub online: bool,
}

/// Draws `avatar` into the square `rect`.
pub fn paint_avatar(ui: &Ui, rect: Rect, avatar: Avatar<'_>) {
    let size = rect.width();
    let painter = ui.painter();
    if !matches!(avatar.face, Face::File(_)) {
        painter.circle_filled(rect.center(), size / 2.0, avatar.color);
    }
    match avatar.face {
        Face::Text(text) => {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                text,
                bold_font(size * 0.36),
                NightPalette::on_accent(),
            );
        }
        Face::File(path) => picture::paint_cover(ui, rect, picture::file(path), size / 2.0),
        Face::Icon(path, color) => {
            let area = Rect::from_center_size(rect.center(), Vec2::splat(size / 2.0));
            icon(path, size / 2.0, color).paint_at(ui, area);
        }
    }
    if avatar.online {
        let at = rect.right_bottom() - Vec2::splat(DOT);
        painter.circle_filled(at, DOT, NightPalette::surface());
        painter.circle(
            at,
            DOT - 2.0,
            NightPalette::online(),
            Stroke::new(0.0, NightPalette::online()),
        );
    }
}

/// An avatar `size` wide.
pub fn avatar(ui: &mut Ui, avatar: Avatar<'_>, size: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    if ui.is_rect_visible(rect) {
        paint_avatar(ui, rect, avatar);
    }
    response
}
