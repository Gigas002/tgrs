//! A message's text: styled and wrapped. What is selected is the caller's to decide.

use std::ops::Range;

use rune::{
    Color, Cursor, Direction, El, Span, TextHighlight, TextStyle, el, rich,
    text::{RichLayoutOptions, measure_line_metrics_styled, measure_with},
};

use super::dust::dust;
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
    /// The widest it may get.
    pub widest: f32,
    /// It is as wide as its longest line; without it, a text of more than one line is as wide
    /// as allowed.
    pub fit: bool,
    /// Hidden spoilers are clouds of dots, not bars.
    pub dust: bool,
}

impl MessageText<'_> {
    /// The stretches that are in the text: others would be a bug of the caller, not worth a
    /// panic.
    fn runs(&self) -> impl Iterator<Item = &StyledRun> + Clone {
        let there = |run: &&StyledRun| self.text.get(run.range.clone()).is_some();
        self.runs.iter().filter(there)
    }

    fn spans(&self) -> Vec<Span> {
        let plain = self.color.unwrap_or_else(P::text_primary);
        self.runs().map(|run| span(run, self, plain)).collect()
    }

    /// How wide it is: as its longest line.
    pub fn width(&self) -> f32 {
        Laid::new(self, &self.spans()).width([0.0; 2])
    }
}

/// What a text ends with: at the end of its last line, or under that if there is no room.
pub struct End {
    /// It.
    pub element: El,
    /// How wide it is.
    pub width: f32,
    /// How high it is: less than what is seen of it, for that to stand out of the text.
    pub height: f32,
    /// Between the line and it.
    pub gap: f32,
}

impl End {
    /// It `by` pixels further out of the text.
    pub fn lowered(self, by: f32) -> Self {
        let height = self.height - by;
        Self {
            element: self.element.h(height),
            height,
            ..self
        }
    }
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
        let hidden = props.dust && !right_to_left(props.text);
        color = if hidden {
            plain.alpha(0.0)
        } else {
            P::spoiler()
        };
        span.bg = (!hidden).then_some(color);
        span.underline = None;
    }
    span.color = Some(color);
    span
}

/// Whether some of `text` runs from right to left: where its parts are isn't known then.
fn right_to_left(text: &str) -> bool {
    text.lines()
        .any(|line| Direction::of(line) == Some(Direction::Rtl))
}

/// A text as it is laid out where it may be `widest` wide.
struct Laid<'a> {
    text: &'a str,
    spans: &'a [Span],
    style: TextStyle,
    widest: f32,
}

impl<'a> Laid<'a> {
    fn new(props: &MessageText<'a>, spans: &'a [Span]) -> Self {
        let mut style = Typeface::message();
        style.line_height = (style.size * Size::message_line()).round();
        Self {
            text: props.text,
            spans,
            style,
            widest: props.widest,
        }
    }

    /// How it wraps.
    const WRAPS: fn() -> RichLayoutOptions = || RichLayoutOptions::default().wrap_anywhere();

    /// The bytes of its lines, with their tops and bottoms.
    fn lines(&self) -> Vec<(Range<usize>, [f32; 2])> {
        let widest = Some(self.widest);
        let lines =
            measure_line_metrics_styled(self.text, self.spans, self.style, widest, Self::WRAPS());
        let lines = lines.into_iter();
        lines
            .map(|line| (line.range, [line.block_min, line.block_max]))
            .collect()
    }

    /// How wide the bytes `part` of one line are.
    fn wide(&self, part: Range<usize>) -> f32 {
        let within = |span: &Span| {
            let start = (span.start as usize).max(part.start);
            let end = (span.end as usize).min(part.end);
            let there = Span::new(start.checked_sub(part.start)?, end.checked_sub(part.start)?);
            (there.start < there.end).then(|| Span {
                start: there.start,
                end: there.end,
                ..span.clone()
            })
        };
        let spans: Vec<Span> = self.spans.iter().filter_map(within).collect();
        let part = &self.text[part];
        measure_with(part, &spans, self.style, None, Self::WRAPS()).0
    }

    /// How wide it is with what it `ends` with, a gap and a width: as its longest line.
    fn width(&self, ends: [f32; 2]) -> f32 {
        let widest = Some(self.widest);
        let (longest, _) = measure_with(self.text, self.spans, self.style, widest, Self::WRAPS());
        let last = self.lines().pop().map_or(0..0, |(range, _)| range);
        let [gap, end] = ends;
        let with_end = self.wide(last) + gap + end;
        // Whole pixels, for a text a little too narrow has one line more
        let room = with_end <= self.widest;
        let width = longest.max(if room { with_end } else { end });
        width.ceil().min(self.widest)
    }

    /// Where the bytes `part` are: a left, a top, a width and a height for each line of them.
    fn places(&self, part: &Range<usize>) -> Vec<[f32; 4]> {
        let lines = self.lines().into_iter();
        let place = |(line, [top, bottom]): (Range<usize>, [f32; 2])| {
            let (start, end) = (part.start.max(line.start), part.end.min(line.end));
            let there = start < end;
            there.then(|| {
                let left = self.wide(line.start..start);
                [left, top, self.wide(start..end), bottom - top]
            })
        };
        lines.filter_map(place).collect()
    }
}

/// The text, as wide as it needs, and what it ends with. What pressing on it does is added to
/// the element with the text by `pressed`: with clouds over it, that is a part of this one.
pub fn message_text(
    props: &MessageText<'_>,
    end: Option<End>,
    pressed: impl FnOnce(El) -> El,
) -> El {
    let runs = props.runs();
    let plain = props.color.unwrap_or_else(P::text_primary);
    let spans = props.spans();
    let strikes = runs
        .clone()
        .filter(|run| run.strikethrough && (props.spoilers || !run.spoiler))
        .map(|run| (run.range.start, run.range.end, None));
    let selected = props.selection.clone().filter(|range| !range.is_empty());
    let ends = end.as_ref().map_or([0.0; 2], |end| [end.gap, end.width]);
    let laid = Laid::new(props, &spans);
    let style = laid.style;
    let fit = props.fit.then(|| laid.width(ends));
    let clouds = props.dust && !props.spoilers && !right_to_left(props.text);
    let hidden = runs.filter(|run| clouds && run.spoiler);
    let places = hidden.flat_map(|run| laid.places(&run.range));
    let clouds: Vec<El> = places
        .map(|[x, y, width, height]| dust(width, height, plain).absolute(x, y))
        .collect();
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
    if let Some(width) = fit {
        // What else is in the bubble can be wider: then what it ends with is at the right there
        text = text.w(width).min_w_frac(1.0);
    }
    if clouds.is_empty() {
        return pressed(text);
    }
    el().shrink().child(pressed(text)).children(clouds)
}

#[cfg(test)]
mod tests;
