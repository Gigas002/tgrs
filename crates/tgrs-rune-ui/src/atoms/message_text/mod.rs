//! A message's text: styled and wrapped. What is selected is the caller's to decide.

use std::ops::Range;

use rune::{
    Color, Cursor, El, Span, TextHighlight, TextStyle, rich,
    text::{RichLayoutOptions, measure_lines_styled, measure_with},
};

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
    /// The user's own message: its links and code have the colors for that.
    pub outgoing: bool,
    /// Links have no line under them.
    pub plain_links: bool,
    /// It gets as wide as its longest line, this at most; without it, a text of more than one
    /// line is as wide as allowed.
    pub fit: Option<f32>,
}

/// What a text ends with: at the end of its last line, or under that if there is no room.
pub struct End {
    /// It.
    pub element: El,
    /// How wide it is.
    pub width: f32,
    /// Between the line and it.
    pub gap: f32,
}

/// The look of `run`.
fn span(run: &StyledRun, props: &MessageText<'_>, plain: Color) -> Span {
    let (link, code_color) = if props.outgoing {
        (P::link_out(), P::code_out())
    } else {
        (P::link_in(), P::code_in())
    };
    let mut color = if run.link || run.mention {
        link
    } else if run.code && code_color.a > 0.0 {
        code_color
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
    let underline = run.underline || (run.link && !props.plain_links);
    span.underline = underline.then_some(color);
    if run.spoiler && !props.spoilers {
        color = P::spoiler();
        span.bg = Some(color);
        span.underline = None;
    }
    span.color = Some(color);
    span
}

/// How wide `text` is with what it `ends` with, a gap and a width, if there is room for
/// `widest`: as wide as its longest line.
fn width(text: &str, spans: &[Span], style: TextStyle, ends: [f32; 2], widest: f32) -> f32 {
    let options = RichLayoutOptions::default().wrap_anywhere();
    let (longest, _) = measure_with(text, spans, style, Some(widest), options);
    let lines = measure_lines_styled(text, spans, style, Some(widest), options);
    let last = lines.last().map_or(0..0, |(range, _)| range.clone());
    let within = |span: &Span| {
        let start = (span.start as usize).max(last.start);
        let end = (span.end as usize).min(last.end);
        let there = Span::new(start.checked_sub(last.start)?, end.checked_sub(last.start)?);
        (there.start < there.end).then(|| Span {
            start: there.start,
            end: there.end,
            ..span.clone()
        })
    };
    let spans: Vec<Span> = spans.iter().filter_map(within).collect();
    let (last, _) = measure_with(&text[last.clone()], &spans, style, None, options);
    let [gap, end] = ends;
    let with_end = last + gap + end;
    // Whole pixels, for a text a little too narrow has one line more
    let width = longest.max(if with_end <= widest { with_end } else { end });
    width.ceil().min(widest)
}

/// The text, as wide as it needs, and what it ends with.
pub fn message_text(props: &MessageText<'_>, end: Option<End>) -> El {
    // What doesn't fit the text would be a bug of the caller, not worth a panic
    let runs = props
        .runs
        .iter()
        .filter(|run| props.text.get(run.range.clone()).is_some());
    let plain = props.color.unwrap_or_else(P::text_primary);
    let spans: Vec<Span> = runs.clone().map(|run| span(run, props, plain)).collect();
    let strikes = runs
        .filter(|run| run.strikethrough && (props.spoilers || !run.spoiler))
        .map(|run| (run.range.start, run.range.end, None));
    let selected = props.selection.clone().filter(|range| !range.is_empty());
    let mut style = Typeface::message();
    style.line_height = (style.size * Size::message_line()).round();
    let ends = end.as_ref().map_or([0.0; 2], |end| [end.gap, end.width]);
    let fit = props.fit;
    let fit = fit.map(|widest| width(props.text, &spans, style, ends, widest));
    let mut text = rich(props.text.to_owned(), spans)
        .strikes(strikes)
        .text_highlights(selected.map(|range| TextHighlight::new(range, P::text_selection())))
        .font(style)
        .color(plain)
        .wrap_anywhere()
        .shrink()
        .cursor(Cursor::Text);
    if let Some(end) = end {
        text = text.trailing_on_last_line(end.gap, end.element);
    }
    match fit {
        // What else is in the bubble can be wider: then what it ends with is at the right there
        Some(width) => text.w(width).min_w_frac(1.0),
        None => text,
    }
}

#[cfg(test)]
mod tests;
