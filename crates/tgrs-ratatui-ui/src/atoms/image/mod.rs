//! An image drawn in the terminal's graphics protocol (sixel, kitty, iTerm2) or, without
//! one, in half blocks, fitted into cells keeping its aspect ratio.

use std::{io::IsTerminal, sync::OnceLock};

use ratatui::{
    Frame,
    layout::{Alignment, Rect},
};
use ratatui_image::{Resize, StatefulImage, picker::Picker, protocol::StatefulProtocol};

/// Asks the terminal how it draws images, once; later calls use the answer. Call it before
/// anything else reads stdin: a query racing a reader loses the answer or eats keys.
pub fn query_terminal() {
    let _ = picker();
}

/// How images are drawn in this terminal, detected once.
fn picker() -> &'static Picker {
    static PICKER: OnceLock<Picker> = OnceLock::new();
    PICKER.get_or_init(|| {
        // Only query the terminal when stdout is a TTY: in tests/CI the
        // query can block or time out.
        if std::io::stdout().is_terminal() {
            Picker::from_query_stdio().unwrap_or_else(|_| Picker::halfblocks())
        } else {
            Picker::halfblocks()
        }
    })
}

/// A decoded image, ready to draw.
pub struct Image {
    protocol: Box<StatefulProtocol>,
    width: u32,
    height: u32,
}

impl Image {
    /// An image to draw.
    pub fn new(image: image::DynamicImage) -> Self {
        Self {
            width: image.width(),
            height: image.height(),
            protocol: Box::new(picker().new_resize_protocol(image)),
        }
    }

    /// Draws the image as large as fits in `area`, keeping its aspect ratio:
    /// aligned horizontally as `alignment` says, and centered vertically
    /// unless `top` is set.
    pub fn draw(&mut self, frame: &mut Frame<'_>, area: Rect, alignment: Alignment, top: bool) {
        let (width, height) = fit(area, self.width, self.height);
        let x = match alignment {
            Alignment::Left => area.x,
            Alignment::Center => area.x + (area.width - width) / 2,
            Alignment::Right => area.right() - width,
        };
        let y = if top {
            area.y
        } else {
            area.y + (area.height - height) / 2
        };
        frame.render_stateful_widget(
            StatefulImage::new().resize(Resize::Fit(None)),
            Rect::new(x, y, width, height),
            self.protocol.as_mut(),
        );
    }
}

/// The size in cells of an image `width`×`height` pixels scaled to fit `area`.
fn fit(area: Rect, width: u32, height: u32) -> (u16, u16) {
    let font = picker().font_size();
    if width == 0 || height == 0 || font.width == 0 || font.height == 0 {
        return (area.width, area.height);
    }
    let (font_w, font_h) = (f32::from(font.width), f32::from(font.height));
    let scale = (f32::from(area.width) * font_w / width as f32)
        .min(f32::from(area.height) * font_h / height as f32);
    let cells_w = ((width as f32 * scale / font_w).ceil() as u16).min(area.width);
    let cells_h = ((height as f32 * scale / font_h).ceil() as u16).min(area.height);
    (cells_w.max(1), cells_h.max(1))
}

#[cfg(test)]
mod tests;
