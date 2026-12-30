//! Text.

use rune::{Color, El, Span, col, rich, tok::TextStyle};

use crate::tokens::{NightPalette as P, Typeface, bold};

/// What text is written in: an element's own font, or a size of the app's.
pub trait Lettering {
    /// As Rune has it.
    fn style(self) -> TextStyle;
}

impl Lettering for TextStyle {
    fn style(self) -> TextStyle {
        self
    }
}

impl Lettering for f32 {
    fn style(self) -> TextStyle {
        TextStyle::new(self, 400.0)
    }
}

/// `words` in one line.
pub fn text(words: impl Into<String>, font: impl Lettering, color: Color) -> El {
    rune::text(words.into()).font(font.style()).color(color)
}

/// `words` in one line, bold.
pub fn strong(words: impl Into<String>, font: impl Lettering, color: Color) -> El {
    text(words, bold(font.style()), color)
}

/// `words` in one line, cut where there is no more space.
pub fn line(words: impl Into<String>, font: impl Lettering, color: Color) -> El {
    text(words, font, color).truncate()
}

/// A bold [`line()`].
pub fn strong_line(words: impl Into<String>, font: impl Lettering, color: Color) -> El {
    strong(words, font, color).truncate()
}

/// `words` in as many lines as they need.
pub fn paragraph(words: impl Into<String>, font: impl Lettering, color: Color) -> El {
    text(words, font, color).wrap_anywhere().shrink()
}

/// A bold [`paragraph`].
pub fn strong_paragraph(words: impl Into<String>, font: impl Lettering, color: Color) -> El {
    strong(words, font, color).wrap_anywhere().shrink()
}

/// A [`paragraph`] of which the first `part` like that is bold.
pub fn partly_strong(words: &str, part: &str, font: impl Lettering, color: Color) -> El {
    let font = font.style();
    let span = words.find(part).map(|at| {
        let mut span = Span::new(at, at + part.len());
        span.weight = Some(bold(font).weight);
        span
    });
    rich(words.to_owned(), span.into_iter().collect())
        .font(font)
        .color(color)
        .wrap_anywhere()
        .shrink()
}

/// A panel's `title`, and under it the `subtitle` in `color` unless it is empty.
pub fn titles(title: impl Into<String>, subtitle: impl Into<String>, color: Color) -> El {
    let title = line(title, Typeface::panel_title(), P::text_primary());
    let subtitle = Some(subtitle.into()).filter(|subtitle| !subtitle.is_empty());
    let subtitle = subtitle.map(|words| line(words, Typeface::panel_subtitle(), color));
    col()
        .grow(1.0)
        .shrink()
        .gap(1.0)
        .child(title)
        .children(subtitle)
}
