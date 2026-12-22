//! Text.

use rune::{Color, El, Family, tok::TextStyle};

/// The system's font in `size`.
pub fn font(size: f32) -> TextStyle {
    TextStyle::new(size, 400.0)
}

/// The system's font in `size`, bold.
pub fn bold_font(size: f32) -> TextStyle {
    TextStyle::new(size, 600.0)
}

/// The font of code in `size`.
pub fn code_font(size: f32) -> TextStyle {
    TextStyle {
        family: Family::Mono,
        ..font(size)
    }
}

/// `words` in one line.
pub fn text(words: impl Into<String>, size: f32, color: Color) -> El {
    rune::text(words.into()).font(font(size)).color(color)
}

/// `words` in one line, bold.
pub fn strong(words: impl Into<String>, size: f32, color: Color) -> El {
    rune::text(words.into()).font(bold_font(size)).color(color)
}

/// `words` in one line, cut where there is no more space.
pub fn line(words: impl Into<String>, size: f32, color: Color) -> El {
    text(words, size, color).truncate()
}

/// A bold [`line()`].
pub fn strong_line(words: impl Into<String>, size: f32, color: Color) -> El {
    strong(words, size, color).truncate()
}

/// `words` in as many lines as they need.
pub fn paragraph(words: impl Into<String>, size: f32, color: Color) -> El {
    text(words, size, color).wrap_anywhere().shrink()
}

/// A bold [`paragraph`].
pub fn strong_paragraph(words: impl Into<String>, size: f32, color: Color) -> El {
    strong(words, size, color).wrap_anywhere().shrink()
}
