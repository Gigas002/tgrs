//! A message's text: styled and wrapped. What is selected is the caller's to decide.

use std::ops::Range;

use rune::{Color, Cursor, El, Span, TextHighlight, rich};

use crate::tokens::{NightPalette as P, Size, Typeface, bold};

/// How a stretch of the text looks.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StyledRun {
    /// Its bytes.
    pub range: Range<usize>,
    /// Bold.
    pub bold: bool,
    /// Italic.
    pub italic: bool,
    /// Underlined.
    pub underline: bool,
    /// Struck through.
    pub strikethrough: bool,
    /// Dimmed, a quote.
    pub dim: bool,
    /// Code.
    pub code: bool,
    /// A link.
    pub link: bool,
    /// A mention or a hashtag.
    pub mention: bool,
    /// Hidden until shown.
    pub spoiler: bool,
}

/// A message's text.
#[derive(Debug, Clone, Default)]
pub struct MessageText<'a> {
    /// The text.
    pub text: &'a str,
    /// Its styled stretches, in order and apart from each other.
    pub runs: &'a [StyledRun],
    /// Spoilers are shown.
    pub spoilers: bool,
    /// The selected bytes.
    pub selection: Option<Range<usize>>,
    /// Its color, if it isn't the usual one.
    pub color: Option<Color>,
}

/// The look of `run`.
fn span(run: &StyledRun, spoilers: bool, plain: Color) -> Span {
    let mut color = if run.link || run.mention {
        P::accent_text()
    } else {
        plain
    };
    if run.dim {
        color = color.alpha(0.72);
    }
    let mut span = Span::new(run.range.start, run.range.end);
    // Its family is that of `Family::Mono`: a span has no other
    let code = Typeface::code();
    span.weight = if run.bold {
        Some(bold(code).weight)
    } else {
        run.code.then_some(code.weight)
    };
    span.mono = run.code;
    span.size = run.code.then_some(code.size);
    span.italic = run.italic;
    span.bg = run.code.then(P::code_bg);
    span.underline = (run.underline || run.link).then_some(color);
    if run.spoiler && !spoilers {
        color = P::spoiler();
        span.bg = Some(color);
        span.underline = None;
    }
    span.color = Some(color);
    span
}

/// The text, as wide as it needs.
pub fn message_text(props: &MessageText<'_>) -> El {
    // What doesn't fit the text would be a bug of the caller, not worth a panic
    let runs = props
        .runs
        .iter()
        .filter(|run| props.text.get(run.range.clone()).is_some());
    let plain = props.color.unwrap_or_else(P::text_primary);
    let spans = runs
        .clone()
        .map(|run| span(run, props.spoilers, plain))
        .collect();
    let strikes = runs
        .filter(|run| run.strikethrough && (props.spoilers || !run.spoiler))
        .map(|run| (run.range.start, run.range.end, None));
    let selected = props.selection.clone().filter(|range| !range.is_empty());
    let mut style = Typeface::message();
    style.line_height = (style.size * Size::message_line()).round();
    rich(props.text.to_owned(), spans)
        .strikes(strikes)
        .text_highlights(selected.map(|range| TextHighlight::new(range, P::text_selection())))
        .font(style)
        .color(plain)
        .wrap_anywhere()
        .shrink()
        .cursor(Cursor::Text)
}

#[cfg(test)]
mod tests;
