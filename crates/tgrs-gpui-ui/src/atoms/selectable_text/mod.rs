//! A message's text: wrapped, styled, and selected with the mouse. What is selected is the
//! caller's to decide.

use std::{ops::Range, rc::Rc, sync::Arc};

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, CursorStyle, DispatchPhase, Element, ElementId, Font,
    FontStyle, FontWeight, GlobalElementId, Hitbox, HitboxBehavior, InspectorElementId, LayoutId,
    LineLayout, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Rgba,
    ShapedLine, SharedString, StrikethroughStyle, Style, TextAlign, TextRun, UnderlineStyle,
    Window, WrappedLine, fill, point, px, size,
};

use super::dust;
use crate::tokens::{NightPalette as P, Size, Typeface, clear, faded};

type DownHandler = Box<dyn Fn(usize, usize, &mut Window, &mut App)>;
type MoveHandler = Box<dyn Fn(usize, &mut Window, &mut App)>;
type UpHandler = Box<dyn Fn(&mut Window, &mut App)>;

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
pub struct MessageText {
    /// The text.
    pub text: SharedString,
    /// Its styled stretches, in order and apart from each other.
    pub runs: Arc<[StyledRun]>,
    /// Spoilers are shown.
    pub spoilers: bool,
    /// Its color, if it isn't the usual one.
    pub color: Option<Rgba>,
    /// The user's own message: its links and code have the colors for that.
    pub outgoing: bool,
    /// Links have no line under them.
    pub plain_links: bool,
    /// The widest it may get.
    pub widest: Pixels,
    /// It is as wide as its longest row; without it, a text that is wrapped is as wide as
    /// allowed.
    pub fit: bool,
    /// Hidden spoilers are clouds of dots, not bars.
    pub dust: bool,
}

/// What a text ends with: at the end of its last line, or under that if there is no room.
pub struct End {
    /// It.
    pub element: AnyElement,
    /// Between the line and it.
    pub gap: Pixels,
    /// How far it is out of the text, to the right and to the bottom.
    pub out: Point<Pixels>,
}

/// The pieces of the bytes `line`, with the run that styles each: together as long as it is.
fn pieces<'a>(
    line: Range<usize>,
    runs: impl Iterator<Item = &'a StyledRun>,
) -> Vec<(usize, Option<&'a StyledRun>)> {
    let mut pieces = Vec::new();
    let mut at = line.start;
    for run in runs {
        let (start, end) = (run.range.start.max(at), run.range.end.min(line.end));
        if start >= end {
            continue;
        }
        if start > at {
            pieces.push((start - at, None));
        }
        pieces.push((end - start, Some(run)));
        at = end;
    }
    if at < line.end {
        pieces.push((line.end - at, None));
    }
    pieces
}

/// Whether some of `text` runs from right to left: where its parts are isn't known then.
fn right_to_left(text: &str) -> bool {
    text.chars().any(
        |c| matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}'),
    )
}

impl MessageText {
    /// The stretches that are in the text: others would be a bug of the caller, not worth a
    /// panic.
    fn runs(&self) -> impl Iterator<Item = &StyledRun> {
        let there = |run: &&StyledRun| self.text.get(run.range.clone()).is_some();
        self.runs.iter().filter(there)
    }

    /// Hidden stretches are clouds: not where their places aren't known.
    fn clouds(&self) -> bool {
        self.dust && !self.spoilers && !right_to_left(&self.text)
    }

    fn plain(&self) -> Rgba {
        self.color.unwrap_or_else(P::text_primary)
    }

    /// How `len` bytes of `run` look in `font`.
    fn text_run(&self, font: &Font, len: usize, run: Option<&StyledRun>) -> TextRun {
        let plain = TextRun {
            len,
            font: font.clone(),
            color: self.plain().into(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let Some(run) = run else { return plain };
        if run.spoiler && !self.spoilers {
            let bar = (!self.clouds()).then(P::spoiler);
            return TextRun {
                color: bar.unwrap_or_else(clear).into(),
                background_color: bar.map(Into::into),
                ..plain
            };
        }
        let (link, code) = if self.outgoing {
            (P::link_out(), P::code_out())
        } else {
            (P::link_in(), P::code_in())
        };
        let color = if run.link || run.mention {
            link
        } else if run.code && code.a > 0.0 {
            code
        } else {
            self.plain()
        };
        let color = if run.dim { faded(color, 0.72) } else { color };
        let mut font = plain.font;
        if run.code {
            let code = Typeface::code();
            if let Some(family) = code.family {
                font.family = family;
            }
            font.weight = code.weight;
        }
        if run.bold {
            font.weight = FontWeight::BOLD;
        }
        if run.italic {
            font.style = FontStyle::Italic;
        }
        let underline = run.underline || (run.link && !self.plain_links);
        TextRun {
            len,
            font,
            color: color.into(),
            background_color: run.code.then(|| P::code_bg().into()),
            underline: underline.then(|| UnderlineStyle {
                color: Some(color.into()),
                thickness: px(1.0),
                wavy: false,
            }),
            strikethrough: run.strikethrough.then(|| StrikethroughStyle {
                color: Some(color.into()),
                thickness: px(1.0),
            }),
        }
    }

    /// Lays it out where it may be `width` wide, in `around` if the theme has no font for it.
    fn lay(&self, around: &Font, width: Pixels, window: &mut Window) -> Laid {
        let face = Typeface::message();
        let mut font = around.clone();
        font.weight = face.weight;
        font.family = face.family.unwrap_or(font.family);
        let mut lines = Vec::new();
        let mut start = 0;
        for part in self.text.split('\n') {
            lines.push(if part.is_empty() || right_to_left(part) {
                self.wrap(part, start, &font, width, window)
            } else {
                self.lay_rows(part, start, &font, width, window)
            });
            start += part.len() + 1;
        }
        Laid {
            text: self.text.clone(),
            lines,
            line_height: (face.size * f32::from(Size::message_line())).round(),
        }
    }

    /// Lays out `part`, which begins at the byte `start`, as GPUI does: that knows letters from
    /// right to left, but not a smaller size for code among others.
    fn wrap(
        &self,
        part: &str,
        start: usize,
        font: &Font,
        width: Pixels,
        window: &mut Window,
    ) -> Line {
        let runs = pieces(start..start + part.len(), self.runs()).into_iter();
        let runs = runs.map(|(len, run)| self.text_run(font, len, run));
        let runs: Vec<TextRun> = runs.collect();
        let words = SharedString::from(part.to_owned());
        let size = Typeface::message().size;
        let system = window.text_system();
        let shaped = system.shape_text(words, size, &runs, Some(width), None);
        let shaped = shaped.ok().and_then(|mut lines| lines.pop());
        Line::wrapped(start, shaped.unwrap_or_default())
    }

    /// Lays out `part`, which begins at the byte `start`. The spaces a row ends with need no
    /// room, unlike GPUI's.
    fn lay_rows(
        &self,
        part: &str,
        start: usize,
        font: &Font,
        width: Pixels,
        window: &mut Window,
    ) -> Line {
        let (code, plain) = (Typeface::code().size, Typeface::message().size);
        // What has letters of one size is shaped together
        let mut chunks: Vec<(Pixels, usize, Vec<TextRun>)> = Vec::new();
        for (len, run) in pieces(start..start + part.len(), self.runs()) {
            let of_code = run.is_some_and(|run| run.code);
            let size = if of_code { code } else { plain };
            let run = self.text_run(font, len, run);
            match chunks.last_mut().filter(|(last, ..)| *last == size) {
                Some((_, all, runs)) => {
                    *all += len;
                    runs.push(run);
                }
                None => chunks.push((size, len, vec![run])),
            }
        }
        let mut rows: Vec<Vec<Segment>> = vec![Vec::new()];
        let mut used = px(0.0);
        let mut at = 0;
        for (size, len, runs) in chunks {
            let words = part.get(at..at + len).unwrap_or_default().to_owned();
            let mut left = window
                .text_system()
                .shape_line(words.into(), size, &runs, None);
            let mut from = start + at;
            at += len;
            while left.len() > 0 {
                let first = rows.last().is_none_or(Vec::is_empty);
                let fits = if used + left.width() <= width {
                    left.len()
                } else {
                    let near = left.closest_index_for_x(width - used);
                    let is_in = |end| left.x_for_index(end) <= width - used;
                    fitting(&left.text, near, is_in, !first)
                };
                let (head, tail) = if fits >= left.len() {
                    (Some(left), None)
                } else if fits == 0 {
                    (None, Some(left))
                } else {
                    let (head, tail) = left.split_at(fits);
                    (Some(head), Some(tail))
                };
                if let Some(line) = head {
                    let segment = Segment {
                        start: from,
                        left: used,
                        line,
                    };
                    from += segment.line.len();
                    used += segment.line.width();
                    if let Some(row) = rows.last_mut() {
                        row.push(segment);
                    }
                }
                let Some(tail) = tail else { break };
                rows.push(Vec::new());
                used = px(0.0);
                left = tail;
            }
        }
        Line::Rows(rows)
    }

    /// How wide it is: as its longest line.
    pub fn width(&self, window: &mut Window) -> Pixels {
        let font = window.text_style().font();
        let laid = self.lay(&font, self.widest, window);
        laid.width(self.widest, None)
    }
}

/// Whether a row may end between two letters.
fn breaks(before: char, after: char) -> bool {
    /// Those that aren't written with spaces between words.
    fn wide(c: char) -> bool {
        matches!(c, '\u{2e80}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}' | '\u{f900}'..='\u{faff}'
            | '\u{ff00}'..='\u{ffef}' | '\u{20000}'..='\u{3ffff}')
    }

    let closing = "、。，．！？」』）】ー…".contains(after);
    before.is_whitespace()
        || (before == '-' && after.is_alphabetic())
        || ((wide(before) || wide(after)) && !after.is_ascii_punctuation() && !closing)
}

/// How many bytes of `text` are in a row that has no room for all of it: up to where it may
/// end, with the spaces there. `near` is about as many as there is room for, and `is_in` tells
/// that for sure. If nothing fits it is one letter, or none if that `may` be.
fn fitting(text: &str, near: usize, is_in: impl Fn(usize) -> bool, may: bool) -> usize {
    let mut fits = text.floor_char_boundary(near);
    while let Some(last) = text[..fits].chars().next_back().filter(|_| !is_in(fits)) {
        fits -= last.len_utf8();
    }
    let rest = &text[fits..];
    let spaces = rest.len() - rest.trim_start().len();
    if spaces > 0 && fits > 0 {
        return fits + spaces;
    }
    let after = text[..fits].char_indices().rev().map(|(_, c)| c);
    let mut after = std::iter::once(rest.chars().next().unwrap_or(' ')).chain(after);
    let end = text[..fits].char_indices().rev().find_map(|(at, before)| {
        let after = after.next()?;
        breaks(before, after).then_some(at + before.len_utf8())
    });
    match (end, text.chars().next()) {
        (Some(end), _) => end,
        (None, _) if may => 0,
        (None, first) => fits.max(first.map_or(0, char::len_utf8)),
    }
}

/// Letters of one size in a row.
struct Segment {
    /// The byte of the text it starts with.
    start: usize,
    /// Where it is.
    left: Pixels,
    line: ShapedLine,
}

/// A line of the text as it was written, in rows.
enum Line {
    /// By GPUI.
    Wrapped {
        /// The byte of the text it starts with.
        start: usize,
        text: WrappedLine,
        /// The byte of it each row starts with, and where that is if it wasn't wrapped.
        rows: Vec<(usize, Pixels)>,
    },
    /// By [`MessageText::lay_rows`].
    Rows(Vec<Vec<Segment>>),
}

impl Line {
    fn wrapped(start: usize, text: WrappedLine) -> Self {
        let runs = &text.unwrapped_layout.runs;
        let starts = text.wrap_boundaries().iter().filter_map(|at| {
            let glyph = runs.get(at.run_ix)?.glyphs.get(at.glyph_ix)?;
            Some((glyph.index, glyph.position.x))
        });
        let rows = std::iter::once((0, px(0.0))).chain(starts).collect();
        Self::Wrapped { start, text, rows }
    }

    fn rows(&self) -> usize {
        match self {
            Self::Wrapped { rows, .. } => rows.len(),
            Self::Rows(rows) => rows.len(),
        }
    }
}

/// A part of a row whose letters are laid out together.
struct Part<'a> {
    row: usize,
    /// Its bytes in the text.
    range: Range<usize>,
    /// The byte of the text the layout starts with, and where that is.
    start: (usize, Pixels),
    /// The spaces it ends with need room, too: GPUI would make it narrower otherwise.
    spaced: bool,
    layout: &'a LineLayout,
}

impl Part<'_> {
    /// Where the byte `at` of the text is.
    fn x(&self, at: usize) -> Pixels {
        let (start, left) = self.start;
        left + self.layout.x_for_index(at.saturating_sub(start))
    }

    /// The byte of the text nearest to `x`.
    fn at(&self, x: Pixels) -> usize {
        let (start, left) = self.start;
        let at = start + self.layout.closest_index_for_x(x - left);
        at.clamp(self.range.start, self.range.end)
    }
}

/// A text as it is laid out.
pub struct Laid {
    text: SharedString,
    lines: Vec<Line>,
    line_height: Pixels,
}

impl Laid {
    fn rows(&self) -> usize {
        self.lines.iter().map(Line::rows).sum()
    }

    /// It has more rows than it was written with.
    fn is_wrapped(&self) -> bool {
        self.rows() > self.lines.len()
    }

    fn parts(&self) -> Vec<Part<'_>> {
        let mut parts = Vec::new();
        let mut above = 0;
        for line in &self.lines {
            match line {
                Line::Wrapped { start, text, rows } => {
                    let ends = rows.iter().skip(1).map(|(end, _)| *end);
                    let ends = ends.chain([text.len()]);
                    let rows = rows.iter().zip(ends).enumerate();
                    parts.extend(rows.map(|(row, ((from, left), end))| Part {
                        row: above + row,
                        range: start + from..start + end,
                        start: (*start, -*left),
                        spaced: true,
                        layout: &text.unwrapped_layout,
                    }));
                }
                Line::Rows(rows) => {
                    for (row, segments) in rows.iter().enumerate() {
                        parts.extend(segments.iter().map(|segment| Part {
                            row: above + row,
                            range: segment.start..segment.start + segment.line.len(),
                            start: (segment.start, segment.left),
                            spaced: false,
                            layout: &segment.line,
                        }));
                    }
                }
            }
            above += line.rows();
        }
        parts
    }

    /// Where the letters of `part` end, without the spaces after them if those need no room.
    fn end(&self, part: &Part<'_>) -> Pixels {
        if part.spaced {
            return part.x(part.range.end);
        }
        let words = self.text.get(part.range.clone()).unwrap_or_default();
        part.x(part.range.start + words.trim_end().len())
    }

    /// Where the last row ends, and whether something as wide as `ends` fits there, where it
    /// may be `widest` wide: a gap and a width.
    fn last(&self, widest: Pixels, ends: [Pixels; 2]) -> Option<Pixels> {
        let last = self.parts().last().map_or(px(0.0), |part| self.end(part));
        let [gap, end] = ends;
        Some(last + gap + end).filter(|all| *all <= widest)
    }

    /// How wide it is with what it `ends` with, a gap and a width: as its longest row.
    fn width(&self, widest: Pixels, ends: Option<[Pixels; 2]>) -> Pixels {
        let rows = self.parts();
        let rows = rows.iter().map(|part| self.end(part));
        let longest = rows.fold(px(0.0), Pixels::max);
        let end = ends.map(|ends| self.last(widest, ends).unwrap_or(ends[1]));
        // Whole pixels, for a text a little too narrow has one line more
        let width = longest.max(end.unwrap_or_default());
        width.ceil().min(widest)
    }

    fn height(&self) -> Pixels {
        self.line_height * self.rows() as f32
    }

    /// Where the bytes `range` are, from the top left of the text on.
    fn places(&self, range: &Range<usize>) -> Vec<Bounds<Pixels>> {
        let parts = self.parts();
        let place = |part: &Part<'_>| {
            let start = range.start.max(part.range.start);
            let end = range.end.min(part.range.end);
            (start < end).then(|| {
                let (left, right) = (part.x(start), part.x(end));
                let at = point(left, self.line_height * part.row as f32);
                Bounds::new(at, size(right - left, self.line_height))
            })
        };
        parts.iter().filter_map(place).collect()
    }

    /// The byte nearest to `at`, seen from the top left of the text.
    fn nearest(&self, at: Point<Pixels>) -> usize {
        let row = (at.y / self.line_height).max(0.0) as usize;
        let row = row.min(self.rows().saturating_sub(1));
        let parts = self.parts();
        let mut parts = parts.iter().filter(|part| part.row == row).peekable();
        while let Some(part) = parts.next() {
            if parts.peek().is_none() || at.x <= part.x(part.range.end) {
                return part.at(at.x);
            }
        }
        self.text.len()
    }

    /// Draws it from `origin` on: what is behind its letters, or them.
    fn paint(&self, origin: Point<Pixels>, behind: bool, window: &mut Window, cx: &mut App) {
        let (left, height) = (TextAlign::Left, self.line_height);
        let mut at = origin;
        // Fails only if a letter can't be drawn
        for line in &self.lines {
            match line {
                Line::Wrapped { text, .. } => {
                    let _ = if behind {
                        text.paint_background(at, height, left, None, window, cx)
                    } else {
                        text.paint(at, height, left, None, window, cx)
                    };
                }
                Line::Rows(rows) => {
                    for (row, segments) in rows.iter().enumerate() {
                        for Segment { left: x, line, .. } in segments {
                            let at = at + point(*x, height * row as f32);
                            let _ = if behind {
                                line.paint_background(at, height, left, None, window, cx)
                            } else {
                                line.paint(at, height, left, None, window, cx)
                            };
                        }
                    }
                }
            }
            at.y += height * line.rows() as f32;
        }
    }
}

/// A [`MessageText`] whose letters can be selected.
pub struct SelectableText {
    id: ElementId,
    text: MessageText,
    /// The message is selected: that isn't known any more when it is laid out.
    in_selected: bool,
    selection: Option<Range<usize>>,
    dragging: bool,
    end: Option<End>,
    down: Option<DownHandler>,
    moved: Option<MoveHandler>,
    up: Option<UpHandler>,
}

impl SelectableText {
    /// `text`, as wide as it needs.
    pub fn new(id: impl Into<ElementId>, text: MessageText) -> Self {
        Self {
            id: id.into(),
            text,
            in_selected: P::is_selected(),
            selection: None,
            dragging: false,
            end: None,
            down: None,
            moved: None,
            up: None,
        }
    }

    /// The selected bytes.
    #[must_use]
    pub fn selection(mut self, range: Option<Range<usize>>) -> Self {
        self.selection = range;
        self
    }

    /// Whether more is being selected.
    #[must_use]
    pub const fn dragging(mut self, dragging: bool) -> Self {
        self.dragging = dragging;
        self
    }

    /// What it ends with.
    #[must_use]
    pub fn ends_with(mut self, end: Option<End>) -> Self {
        self.end = end;
        self
    }

    /// Called for a press, with the byte nearest to it and how many there were in a row.
    #[must_use]
    pub fn on_mouse_down(
        mut self,
        f: impl Fn(usize, usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.down = Some(Box::new(f));
        self
    }

    /// Called while more is being selected, with the byte nearest to the pointer.
    #[must_use]
    pub fn on_mouse_move(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.moved = Some(Box::new(f));
        self
    }

    /// Called when nothing more is.
    #[must_use]
    pub fn on_mouse_up(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.up = Some(Box::new(f));
        self
    }
}

/// What it ends with takes this much: a gap, and a width and a height.
type Ends = Option<(Pixels, gpui::Size<Pixels>)>;

/// How large `laid` is where it may be `widest` wide, with what it ends with.
fn sized(laid: &Laid, widest: Pixels, ends: Ends) -> gpui::Size<Pixels> {
    let widths = ends.map(|(gap, end)| [gap, end.width]);
    let under = ends.filter(|(gap, end)| laid.last(widest, [*gap, end.width]).is_none());
    let under = under.map_or(px(0.0), |(_, end)| end.height);
    size(laid.width(widest, widths), laid.height() + under)
}

impl Element for SelectableText {
    type RequestLayoutState = Font;
    type PrepaintState = (Rc<Laid>, Hitbox);

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Font) {
        // Not known any more while the text is measured
        let font = window.text_style().font();
        let ends = self.end.as_mut().map(|end| {
            let room = AvailableSpace::MaxContent;
            let whole = end.element.layout_as_root(size(room, room), window, cx);
            let inside = size(whole.width - end.out.x, whole.height - end.out.y);
            (end.gap, inside)
        });
        let mut style = Style::default();
        style.size.width = gpui::relative(1.0).into();
        let (text, of, in_selected) = (self.text.clone(), font.clone(), self.in_selected);
        let layout = window.request_measured_layout(style, move |known, available, window, _| {
            let room = known.width.or(match available.width {
                AvailableSpace::Definite(width) => Some(width),
                _ => None,
            });
            let widest = room.unwrap_or(text.widest);
            let laid = P::in_message(in_selected, || text.lay(&of, widest, window));
            let sized = sized(&laid, widest, ends);
            if text.fit || !laid.is_wrapped() {
                sized
            } else {
                size(widest, sized.height)
            }
        });
        (layout, font)
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        font: &mut Font,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let width = bounds.size.width.max(px(1.0));
        let laid = P::in_message(self.in_selected, || self.text.lay(font, width, window));
        if let Some(end) = &mut self.end {
            let room = AvailableSpace::MaxContent;
            let whole = end.element.layout_as_root(size(room, room), window, cx);
            let corner = bounds.bottom_right() + end.out - point(whole.width, whole.height);
            end.element.prepaint_at(corner, window, cx);
        }
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        (Rc::new(laid), hitbox)
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _font: &mut Font,
        (laid, hitbox): &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        window.set_cursor_style(CursorStyle::IBeam, hitbox);
        let origin = bounds.origin;
        laid.paint(origin, true, window, cx);
        for place in self.selection.iter().flat_map(|range| laid.places(range)) {
            window.paint_quad(fill(place + origin, P::text_selection()));
        }
        laid.paint(origin, false, window, cx);
        if self.text.clouds() {
            let color = P::in_message(self.in_selected, || self.text.plain());
            let hidden = self.text.runs().filter(|run| run.spoiler);
            for place in hidden.flat_map(|run| laid.places(&run.range)) {
                dust::paint(place + origin, color, window, cx);
            }
        }
        if let Some(end) = &mut self.end {
            end.element.paint(window, cx);
        }

        if let Some(down) = self.down.take() {
            let (laid, hitbox) = (Rc::clone(laid), hitbox.clone());
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                let pressed = phase == DispatchPhase::Bubble
                    && event.button == MouseButton::Left
                    && !event.modifiers.control;
                if pressed && hitbox.is_hovered(window) {
                    cx.stop_propagation();
                    let at = laid.nearest(event.position - origin);
                    down(at, event.click_count, window, cx);
                }
            });
        }
        if !self.dragging {
            return;
        }
        if let Some(moved) = self.moved.take() {
            let laid = Rc::clone(laid);
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                let pressed = event.pressed_button == Some(MouseButton::Left);
                if phase == DispatchPhase::Bubble && pressed {
                    cx.stop_propagation();
                    moved(laid.nearest(event.position - origin), window, cx);
                }
            });
        }
        if let Some(up) = self.up.take() {
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
                    up(window, cx);
                }
            });
        }
    }
}

#[cfg(test)]
mod tests;
