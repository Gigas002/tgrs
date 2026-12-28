//! Text in the design system's sizes and weights.

use egui::{Color32, FontFamily, FontId, Label, Response, RichText, TextWrapMode, Ui, WidgetText};

use crate::tokens::BOLD;

/// The bold font at `size`.
pub fn bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(BOLD.into()))
}

/// `text` at `size` in `color`.
pub fn text(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(text).size(size).color(color)
}

/// `text` in `font`, one of [`Typeface`](crate::tokens::Typeface)'s.
pub fn styled(text: impl Into<String>, font: FontId, color: Color32) -> RichText {
    RichText::new(text).font(font).color(color)
}

/// Bold [`text`].
pub fn strong(text: impl Into<String>, size: f32, color: Color32) -> RichText {
    self::text(text, size, color).font(bold_font(size))
}

/// Text that wraps.
pub fn label(ui: &mut Ui, text: impl Into<WidgetText>) -> Response {
    ui.add(Label::new(text).wrap())
}

/// One line of text, cut with `…` where it doesn't fit.
pub fn line(ui: &mut Ui, text: impl Into<WidgetText>) -> Response {
    ui.add(Label::new(text).wrap_mode(TextWrapMode::Truncate))
}
