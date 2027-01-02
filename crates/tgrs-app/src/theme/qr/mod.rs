//! `[qr]`: every QR code, such as those to sign in and of a profile.

use tgrs_assets::Tokens;

use super::reader::Reader;
use crate::qr::{QUIET_ZONE, Style};

#[cfg(test)]
mod tests;

/// The smallest and the largest code, in logical pixels.
const SIZES: (f32, f32) = (100.0, 1024.0);
/// The widest margin and the largest radius, in logical pixels.
const MAX_SPACE: f32 = 200.0;
/// The space around the picture when the theme sets no margin.
const PADDING: f32 = 10.0;
/// How much of the code's width the mark covers: 44 of the 164 pixels Telegram Desktop's
/// code to sign in has.
const MARK: f32 = 44.0 / 164.0;

/// `[qr]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QrCodes {
    /// tgrs's mark is in the middle.
    pub mark: bool,
    /// The most a code can be wide.
    pub size: f32,
    /// From the code to the edge of its white plate; `None` for the empty modules that the
    /// standard asks for, which are then a part of `size`.
    pub margin: Option<f32>,
    /// The corners of the plate.
    pub radius: f32,
}

/// Where a code is on its white plate, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plate {
    /// Width of the code's picture.
    pub picture: f32,
    /// From the picture to the plate's edge.
    pub padding: f32,
    /// The corners of the plate.
    pub radius: f32,
    /// Width of the mark in the middle.
    pub mark: Option<f32>,
}

impl Default for QrCodes {
    fn default() -> Self {
        Self {
            mark: false,
            size: 220.0,
            margin: None,
            radius: 12.0,
        }
    }
}

impl QrCodes {
    /// Lays `[qr]` over these.
    pub(super) fn read(&mut self, reader: &mut Reader, fields: &toml::Table) {
        for (name, value) in fields {
            let entry = format!("[qr] {name}");
            match name.as_str() {
                "mark" => self.mark = reader.flag(&entry, value).unwrap_or(self.mark),
                "size" => {
                    let size = reader.number(&entry, value, SIZES.0, SIZES.1);
                    self.size = size.unwrap_or(self.size);
                }
                "margin" => {
                    let margin = reader.number(&entry, value, 0.0, MAX_SPACE);
                    self.margin = margin.or(self.margin);
                }
                "radius" => {
                    let radius = reader.number(&entry, value, 0.0, MAX_SPACE);
                    self.radius = radius.unwrap_or(self.radius);
                }
                _ => reader.skip(&entry, "is unknown"),
            }
        }
    }

    /// How the codes are made, in the colors of `tokens`.
    pub fn style(&self, tokens: &Tokens) -> Style {
        Style {
            marked: self.mark,
            color: tokens.color("qr.code"),
            quiet_zone: self.margin.is_none(),
        }
    }

    /// The plate of a code `modules` wide. With a margin of its own, a module has a whole
    /// number of pixels, so that every line is sharp.
    pub fn plate(&self, modules: usize) -> Plate {
        let width = modules.max(1) as f32;
        let (picture, code, padding) = match self.margin {
            None => {
                let module = self.size / (width + 2.0 * QUIET_ZONE as f32);
                (self.size, module * width, PADDING)
            }
            Some(margin) => {
                let code = (self.size / width).floor().max(1.0) * width;
                (code, code, margin)
            }
        };
        Plate {
            picture,
            padding,
            radius: self.radius,
            mark: self.mark.then_some(code * MARK),
        }
    }
}
