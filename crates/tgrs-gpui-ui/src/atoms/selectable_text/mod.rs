//! Wrapped, mouse-selectable text atom for GPUI message bubbles.
//!
//! Supports click-drag character selection, double-click word selection, and
//! triple-click full-text selection while painting crisp selection highlight
//! rectangles across wrapped lines.

use std::{ops::Range, sync::Arc};

use gpui::{
    App, AvailableSpace, Bounds, CursorStyle, Element, ElementId, Font, FontStyle, FontWeight,
    GlobalElementId, Hitbox, HitboxBehavior, Hsla, InspectorElementId, LayoutId, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, ShapedLine, SharedString, Size,
    StrikethroughStyle, Style, TextAlign, TextRun, UnderlineStyle, Window, WrappedLine, fill,
    point, px, size,
};

use crate::tokens::{Face, NightPalette, Typeface};

type DownHandler = Box<dyn Fn(usize, usize, &mut Window, &mut App)>;
type MoveHandler = Box<dyn Fn(usize, &mut Window, &mut App)>;
type UpHandler = Box<dyn Fn(&mut Window, &mut App)>;

/// Toolkit-local style run over a UTF-8 byte range of [`SelectableText`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyledRun {
    /// UTF-8 byte range within the element's full text.
    pub range: Range<usize>,
    /// Bold weight.
    pub bold: bool,
    /// Italic slant.
    pub italic: bool,
    /// Underlined text.
    pub underline: bool,
    /// Struck-through text.
    pub strikethrough: bool,
    /// Dimmed quote text.
    pub dim: bool,
    /// Monospace inline code or preformatted block.
    pub code: bool,
    /// Hyperlink text.
    pub link: bool,
    /// `@username` mention or hashtag.
    pub mention: bool,
    /// Telegram spoiler (obscured until revealed).
    pub spoiler: bool,
}

/// Safely slices `part[start..end]`, clamping to `part.len()` and UTF-8 char
/// boundaries so stale or malformed run offsets never panic.
pub fn safe_slice(part: &str, start: usize, end: usize) -> &str {
    let clamped_start = part.floor_char_boundary(start.min(part.len()));
    let clamped_end = part.ceil_char_boundary(end.min(part.len()));
    if clamped_start >= clamped_end {
        ""
    } else {
        part.get(clamped_start..clamped_end).unwrap_or("")
    }
}

/// Slices full-text [`StyledRun`]s to the byte window `line_range` (`start..end`),
/// returning contiguous `(byte_len, Option<StyledRun>)` segments whose lengths sum
/// to `line_range.len()`.
pub fn slice_runs_for_line(
    line_range: Range<usize>,
    styled_runs: &[StyledRun],
) -> Vec<(usize, Option<StyledRun>)> {
    let total_len = line_range.end.saturating_sub(line_range.start);
    if total_len == 0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut cursor = line_range.start;
    for run in styled_runs {
        if run.range.end <= cursor {
            continue;
        }
        if run.range.start >= line_range.end {
            break;
        }
        let seg_start = run.range.start.max(cursor);
        let seg_end = run.range.end.min(line_range.end);
        if seg_start > cursor {
            out.push((seg_start - cursor, None));
        }
        if seg_end > seg_start {
            out.push((seg_end - seg_start, Some(run.clone())));
            cursor = seg_end;
        }
    }
    if cursor < line_range.end {
        out.push((line_range.end - cursor, None));
    }
    out
}

/// Mouse-selectable wrapped text element for GPUI.
pub struct SelectableText {
    id: ElementId,
    text: SharedString,
    text_color: Hsla,
    accent_color: Hsla,
    code_bg: Hsla,
    spoiler_bg: Hsla,
    selection_bg: Hsla,
    face: Face,
    code: Face,
    font: Option<Font>,
    styled_runs: Arc<Vec<StyledRun>>,
    spoiler_revealed: bool,
    selection: Option<Range<usize>>,
    is_dragging: bool,
    on_mouse_down: Option<DownHandler>,
    on_mouse_move: Option<MoveHandler>,
    on_mouse_up: Option<UpHandler>,
}

impl SelectableText {
    /// Creates a new selectable wrapped text element.
    pub fn new(
        id: impl Into<ElementId>,
        text: impl Into<SharedString>,
        text_color: Hsla,
        selection_bg: Hsla,
    ) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            text_color,
            accent_color: text_color,
            code_bg: NightPalette::code_bg().into(),
            spoiler_bg: NightPalette::spoiler().into(),
            selection_bg,
            face: Typeface::message(),
            code: Typeface::code(),
            font: None,
            styled_runs: Arc::new(Vec::new()),
            spoiler_revealed: false,
            selection: None,
            is_dragging: false,
            on_mouse_down: None,
            on_mouse_move: None,
            on_mouse_up: None,
        }
    }

    /// Sets formatted entity style runs (sorted, non-overlapping UTF-8 byte ranges).
    pub fn styled_runs(mut self, runs: Vec<StyledRun>) -> Self {
        self.styled_runs = Arc::new(runs);
        self
    }

    /// Sets the accent color used for links and `@mentions`.
    pub fn accent_color(mut self, color: Hsla) -> Self {
        self.accent_color = color;
        self
    }

    /// Controls whether spoiler spans are revealed (`true`) or obscured (`false`).
    pub fn spoiler_revealed(mut self, revealed: bool) -> Self {
        self.spoiler_revealed = revealed;
        self
    }

    /// Sets the currently highlighted UTF-8 byte range, if any.
    pub fn selection(mut self, range: Option<Range<usize>>) -> Self {
        self.selection = range;
        self
    }

    /// Marks whether a mouse drag selection is currently active for this text.
    pub fn dragging(mut self, is_dragging: bool) -> Self {
        self.is_dragging = is_dragging;
        self
    }

    /// Called on primary mouse down with `(byte_offset, click_count)`.
    pub fn on_mouse_down(
        mut self,
        f: impl Fn(usize, usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_mouse_down = Some(Box::new(f));
        self
    }

    /// Called on mouse move while dragging with `byte_offset`.
    pub fn on_mouse_move(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_mouse_move = Some(Box::new(f));
        self
    }

    /// Called on primary mouse up while dragging.
    pub fn on_mouse_up(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_mouse_up = Some(Box::new(f));
        self
    }
}

/// The height of a line of text of `size`.
fn line_height(size: Pixels) -> Pixels {
    size * (20.0 / 14.0)
}

/// One inline fragment on a mixed-size visual row.
struct MixedSegment {
    /// Byte offset in the element's full text where `line` begins.
    start: usize,
    /// Horizontal offset from the paragraph's left edge.
    x: Pixels,
    line: ShapedLine,
}

/// One wrapped visual row in a paragraph that mixes body text and inline code at different sizes.
struct MixedRow {
    line_height: Pixels,
    width: Pixels,
    segments: Vec<MixedSegment>,
}

/// A line of the text as written, wrapped.
enum Paragraph {
    /// Fast path: every run in the paragraph shares one font size (plain text or whole-line code).
    Wrapped {
        /// Where it starts in the text.
        start: usize,
        text: WrappedLine,
        /// Of each of the lines it is wrapped into.
        line_height: Pixels,
    },
    /// Mixed path: inline code spans shaped at `[fonts.code]` size alongside body text.
    Mixed { rows: Vec<MixedRow> },
}

impl Paragraph {
    fn height(&self) -> Pixels {
        match self {
            Self::Wrapped {
                text, line_height, ..
            } => text.size(*line_height).height.max(*line_height),
            Self::Mixed { rows } => rows.iter().fold(px(0.0), |acc, row| acc + row.line_height),
        }
    }
}

/// Picks a UTF-8 split index within `text` that fits in `remaining`, preferring whitespace so
/// words wrap cleanly. Returns `0` when the first character does not fit and `allow_empty` is true.
fn split_index_for_width(line: &ShapedLine, remaining: Pixels, allow_empty: bool) -> usize {
    let text = line.text.as_ref();
    if text.is_empty() {
        return 0;
    }
    let mut fit = line.closest_index_for_x(remaining).min(text.len());
    while fit > 0 && !text.is_char_boundary(fit) {
        fit -= 1;
    }
    // `closest_index_for_x` can round up to the next character if past its midpoint; step back
    // until the prefix actually fits within `remaining`.
    while fit > 0 && line.x_for_index(fit) > remaining {
        fit = text[..fit]
            .char_indices()
            .next_back()
            .map_or(0, |(idx, _)| idx);
    }
    if fit == 0 {
        if allow_empty {
            return 0;
        }
        return text
            .char_indices()
            .nth(1)
            .map_or(text.len(), |(idx, _)| idx);
    }
    if fit < text.len() {
        // Prefer breaking right after the last ASCII whitespace in the fitting prefix.
        if let Some(ws) = text[..fit].rfind(char::is_whitespace) {
            let after_ws = ws + text[ws..].chars().next().map_or(1, char::len_utf8);
            if after_ws > 0 && after_ws <= fit {
                return after_ws;
            }
        }
    }
    fit
}

/// Shaped paragraph data carried between layout and paint.
pub struct ShapedParagraph {
    lines: Arc<Vec<Paragraph>>,
    total_height: Pixels,
    hitbox: Option<Hitbox>,
}

impl SelectableText {
    /// Font size for a run: `[fonts.code]` size for code spans, body face size otherwise.
    fn run_font_size(&self, is_code: bool) -> Pixels {
        if is_code {
            self.code.size
        } else {
            self.face.size
        }
    }

    /// Whether `line` mixes code and non-code runs with distinct font sizes.
    fn needs_mixed_shaping(&self, line: Range<usize>) -> bool {
        if self.code.size == self.face.size || self.styled_runs.is_empty() || line.is_empty() {
            return false;
        }
        let runs = slice_runs_for_line(line, &self.styled_runs);
        let has_code = runs
            .iter()
            .any(|(_, run)| run.as_ref().is_some_and(|r| r.code));
        let has_non_code = runs
            .iter()
            .any(|(_, run)| run.as_ref().is_none_or(|r| !r.code));
        has_code && has_non_code
    }

    fn build_text_run(
        &self,
        base_font: &Font,
        seg_len: usize,
        maybe_style: Option<&StyledRun>,
    ) -> TextRun {
        let mut run_font = base_font.clone();
        let mut color = self.text_color;
        let mut background_color = None;
        let mut underline = None;
        let mut strikethrough = None;
        if let Some(st) = maybe_style {
            if st.italic {
                run_font.style = FontStyle::Italic;
            }
            if st.code {
                if let Some(family) = &self.code.family {
                    run_font.family = family.clone();
                }
                run_font.weight = self.code.weight;
                background_color = Some(self.code_bg);
            }
            if st.bold {
                run_font.weight = FontWeight::BOLD;
            }
            if st.link || st.mention {
                color = self.accent_color;
            }
            if st.dim {
                color = Hsla {
                    a: color.a * 0.72,
                    ..color
                };
            }
            if st.underline || st.link {
                underline = Some(UnderlineStyle {
                    color: Some(color),
                    thickness: px(1.0),
                    wavy: false,
                });
            }
            if st.strikethrough {
                strikethrough = Some(StrikethroughStyle {
                    color: Some(color),
                    thickness: px(1.0),
                });
            }
            if st.spoiler && !self.spoiler_revealed {
                color = self.spoiler_bg;
                background_color = Some(self.spoiler_bg);
                underline = None;
                strikethrough = None;
            }
        }
        TextRun {
            len: seg_len,
            font: run_font,
            color,
            background_color,
            underline,
            strikethrough,
        }
    }

    fn shape_mixed_paragraph(
        &self,
        part: &str,
        offset: usize,
        base_font: &Font,
        wrap_width: Option<Pixels>,
        window: &mut Window,
    ) -> (Vec<MixedRow>, Pixels, Pixels) {
        let line_end = offset + part.len();
        let row_height = line_height(self.face.size).max(line_height(self.code.size));
        let mut rows: Vec<MixedRow> = vec![MixedRow {
            line_height: row_height,
            width: px(0.0),
            segments: Vec::new(),
        }];

        let mut cursor = offset;
        for (seg_len, maybe_style) in slice_runs_for_line(offset..line_end, &self.styled_runs) {
            if seg_len == 0 {
                continue;
            }
            let local_start = cursor.saturating_sub(offset);
            let seg_text = safe_slice(part, local_start, local_start.saturating_add(seg_len));
            if seg_text.is_empty() {
                cursor = cursor.saturating_add(seg_len);
                continue;
            }
            let is_code = maybe_style.as_ref().is_some_and(|r| r.code);
            let font_size = self.run_font_size(is_code);
            let run = self.build_text_run(base_font, seg_text.len(), maybe_style.as_ref());
            let mut remaining_line = window.text_system().shape_line(
                SharedString::from(seg_text.to_owned()),
                font_size,
                &[run],
                None,
            );
            let mut seg_start = cursor;

            while !remaining_line.text.is_empty() {
                let row = rows.last_mut().unwrap();
                let fits =
                    wrap_width.is_none_or(|max_w| row.width + remaining_line.width() <= max_w);
                if fits {
                    let x = row.width;
                    let w = remaining_line.width();
                    row.width += w;
                    row.segments.push(MixedSegment {
                        start: seg_start,
                        x,
                        line: remaining_line,
                    });
                    break;
                }

                let max_w = wrap_width.unwrap();
                let avail = (max_w - row.width).max(px(0.0));
                let split = split_index_for_width(&remaining_line, avail, !row.segments.is_empty());
                if split == 0 {
                    // Start a fresh visual row and try placing this segment there.
                    rows.push(MixedRow {
                        line_height: row_height,
                        width: px(0.0),
                        segments: Vec::new(),
                    });
                    continue;
                }
                if split >= remaining_line.len() {
                    let x = row.width;
                    let w = remaining_line.width();
                    row.width += w;
                    row.segments.push(MixedSegment {
                        start: seg_start,
                        x,
                        line: remaining_line,
                    });
                    break;
                }

                let (head, tail) = remaining_line.split_at(split);
                let head_len = head.len();
                let x = row.width;
                let w = head.width();
                row.width += w;
                row.segments.push(MixedSegment {
                    start: seg_start,
                    x,
                    line: head,
                });
                seg_start += head_len;
                remaining_line = tail;
                rows.push(MixedRow {
                    line_height: row_height,
                    width: px(0.0),
                    segments: Vec::new(),
                });
            }
            cursor += seg_len;
        }

        let max_w = rows.iter().fold(px(0.0), |acc, row| acc.max(row.width));
        let total_h = rows.iter().fold(px(0.0), |acc, row| acc + row.line_height);
        (rows, max_w, total_h)
    }

    fn shape_for_width(
        &self,
        wrap_width: Option<Pixels>,
        window: &mut Window,
    ) -> (Vec<Paragraph>, Size<Pixels>) {
        let around = || window.text_style().font();
        let mut font = self.font.clone().unwrap_or_else(around);
        font.weight = self.face.weight;
        if let Some(family) = &self.face.family {
            font.family = family.clone();
        }
        let mut lines = Vec::new();
        let mut max_w = px(0.0);
        let mut total_h = px(0.0);

        let mut offset = 0usize;
        for part in self.text.split('\n') {
            let line_end = offset + part.len();
            if self.needs_mixed_shaping(offset..line_end) {
                let (rows, w, h) =
                    self.shape_mixed_paragraph(part, offset, &font, wrap_width, window);
                max_w = max_w.max(w);
                total_h += h;
                lines.push(Paragraph::Mixed { rows });
                offset += part.len() + 1;
                continue;
            }
            let runs: Vec<TextRun> = if self.styled_runs.is_empty() || part.is_empty() {
                vec![TextRun {
                    len: part.len(),
                    font: font.clone(),
                    color: self.text_color,
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                }]
            } else {
                slice_runs_for_line(offset..line_end, &self.styled_runs)
                    .into_iter()
                    .map(|(seg_len, maybe_style)| {
                        self.build_text_run(&font, seg_len, maybe_style.as_ref())
                    })
                    .collect()
            };
            let size = self.line_size(offset..line_end);
            let line_height = line_height(size);
            let shaped = window
                .text_system()
                .shape_text(
                    SharedString::from(part.to_owned()),
                    size,
                    &runs,
                    wrap_width,
                    None,
                )
                .ok()
                .and_then(|mut v| v.pop());
            if let Some(wl) = shaped {
                let sz = wl.size(line_height);
                max_w = max_w.max(sz.width);
                total_h += sz.height.max(line_height);
                lines.push(Paragraph::Wrapped {
                    start: offset,
                    text: wl,
                    line_height,
                });
            } else {
                total_h += line_height;
            }
            offset += part.len() + 1;
        }
        (lines, size(max_w, total_h.max(line_height(self.face.size))))
    }

    /// The size of the text in `line` for the uniform-size fast path: whole-line code uses
    /// `[fonts.code]`; mixed lines are shaped per-span via [`Self::shape_mixed_paragraph`].
    fn line_size(&self, line: Range<usize>) -> Pixels {
        let runs = slice_runs_for_line(line, &self.styled_runs);
        let code = |(_, run): &(usize, Option<StyledRun>)| run.as_ref().is_some_and(|r| r.code);
        if !runs.is_empty() && runs.iter().all(code) {
            self.code.size
        } else {
            self.face.size
        }
    }
}

fn byte_index_for_point(
    lines: &[Paragraph],
    origin: Point<Pixels>,
    pos: Point<Pixels>,
    text_len: usize,
) -> usize {
    let mut y = origin.y;
    for (idx, line) in lines.iter().enumerate() {
        let h = line.height();
        let is_last = idx + 1 == lines.len();
        if pos.y < y + h || is_last {
            match line {
                Paragraph::Wrapped {
                    start,
                    text,
                    line_height,
                } => {
                    let rel = point((pos.x - origin.x).max(px(0.0)), (pos.y - y).max(px(0.0)));
                    let local = text
                        .closest_index_for_position(rel, *line_height)
                        .unwrap_or_else(|e| e);
                    return (*start + local).min(text_len);
                }
                Paragraph::Mixed { rows } => {
                    let mut row_y = y;
                    let rel_x = (pos.x - origin.x).max(px(0.0));
                    for (row_idx, row) in rows.iter().enumerate() {
                        let is_last_row = row_idx + 1 == rows.len();
                        if pos.y < row_y + row.line_height || is_last_row {
                            for (seg_idx, seg) in row.segments.iter().enumerate() {
                                let is_last_seg = seg_idx + 1 == row.segments.len();
                                let seg_end_x = seg.x + seg.line.width();
                                if rel_x <= seg_end_x || is_last_seg {
                                    let local_x = (rel_x - seg.x).max(px(0.0));
                                    let local = seg.line.closest_index_for_x(local_x);
                                    return (seg.start + local).min(text_len);
                                }
                            }
                            return text_len;
                        }
                        row_y += row.line_height;
                    }
                    return text_len;
                }
            }
        }
        y += h;
    }
    text_len
}

impl Element for SelectableText {
    type RequestLayoutState = ();
    type PrepaintState = ShapedParagraph;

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
        _cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        // Not known any more while the text is measured
        self.font = Some(window.text_style().font());
        let mut style = Style::default();
        style.size.width = gpui::relative(1.0).into();

        let text = self.text.clone();
        let text_color = self.text_color;
        let accent_color = self.accent_color;
        let code_bg = self.code_bg;
        let spoiler_bg = self.spoiler_bg;
        let selection_bg = self.selection_bg;
        let (face, code, font) = (self.face.clone(), self.code.clone(), self.font.clone());
        let styled_runs = Arc::clone(&self.styled_runs);
        let spoiler_revealed = self.spoiler_revealed;

        let layout_id =
            window.request_measured_layout(style, move |known, available, window, _| {
                let wrap_width = match (known.width, available.width) {
                    (Some(w), _) => Some(w),
                    (None, AvailableSpace::Definite(w)) => Some(w),
                    _ => None,
                };
                let probe = SelectableText {
                    id: ElementId::Name("probe".into()),
                    text: text.clone(),
                    text_color,
                    accent_color,
                    code_bg,
                    spoiler_bg,
                    selection_bg,
                    face: face.clone(),
                    code: code.clone(),
                    font: font.clone(),
                    styled_runs: Arc::clone(&styled_runs),
                    spoiler_revealed,
                    selection: None,
                    is_dragging: false,
                    on_mouse_down: None,
                    on_mouse_move: None,
                    on_mouse_up: None,
                };
                let (_, sz) = probe.shape_for_width(wrap_width, window);
                size(
                    wrap_width.unwrap_or(sz.width).min(sz.width.max(px(1.0))),
                    sz.height,
                )
            });
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        _cx: &mut App,
    ) -> Self::PrepaintState {
        let (lines, sz) = self.shape_for_width(Some(bounds.size.width.max(px(20.0))), window);
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        ShapedParagraph {
            lines: Arc::new(lines),
            total_height: sz.height,
            hitbox: Some(hitbox),
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(hitbox) = &prepaint.hitbox {
            window.set_cursor_style(CursorStyle::IBeam, hitbox);
        }

        let _ = prepaint.total_height;

        // Behind code and hidden spoilers
        let mut y = bounds.origin.y;
        for line in prepaint.lines.iter() {
            match line {
                Paragraph::Wrapped {
                    text, line_height, ..
                } => {
                    let _ = text.paint_background(
                        point(bounds.origin.x, y),
                        *line_height,
                        TextAlign::Left,
                        None,
                        window,
                        cx,
                    );
                }
                Paragraph::Mixed { rows } => {
                    let mut row_y = y;
                    for row in rows {
                        for seg in &row.segments {
                            let _ = seg.line.paint_background(
                                point(bounds.origin.x + seg.x, row_y),
                                row.line_height,
                                TextAlign::Left,
                                None,
                                window,
                                cx,
                            );
                        }
                        row_y += row.line_height;
                    }
                }
            }
            y += line.height();
        }

        // 1. Paint selection highlight rectangles across wrapped lines.
        if let Some(sel) = &self.selection
            && sel.start < sel.end
        {
            let mut y = bounds.origin.y;
            for line in prepaint.lines.iter() {
                let h = line.height();
                match line {
                    Paragraph::Wrapped {
                        start: base_offset,
                        text: wl,
                        line_height,
                    } => {
                        let line_height = *line_height;
                        let part_len = wl.len();
                        let part_end = *base_offset + part_len;
                        if sel.end > *base_offset && sel.start < part_end {
                            let local_start = sel.start.saturating_sub(*base_offset).min(part_len);
                            let local_end = sel.end.saturating_sub(*base_offset).min(part_len);
                            if let (Some(p0), Some(p1)) = (
                                wl.position_for_index(local_start, line_height),
                                wl.position_for_index(local_end, line_height),
                            ) {
                                if (p0.y - p1.y).abs() < px(1.0) {
                                    let rect = Bounds::new(
                                        point(bounds.origin.x + p0.x, y + p0.y),
                                        size((p1.x - p0.x).max(px(3.0)), line_height),
                                    );
                                    window.paint_quad(fill(rect, self.selection_bg));
                                } else {
                                    // Multi-line selection within one wrapped paragraph:
                                    // first line from p0.x to right edge, middle full lines, last line to p1.x.
                                    let w_full = bounds.size.width;
                                    let first = Bounds::new(
                                        point(bounds.origin.x + p0.x, y + p0.y),
                                        size((w_full - p0.x).max(px(4.0)), line_height),
                                    );
                                    window.paint_quad(fill(first, self.selection_bg));
                                    let mut mid_y = p0.y + line_height;
                                    while mid_y + px(1.0) < p1.y {
                                        let mid = Bounds::new(
                                            point(bounds.origin.x, y + mid_y),
                                            size(w_full, line_height),
                                        );
                                        window.paint_quad(fill(mid, self.selection_bg));
                                        mid_y += line_height;
                                    }
                                    let last = Bounds::new(
                                        point(bounds.origin.x, y + p1.y),
                                        size(p1.x.max(px(4.0)), line_height),
                                    );
                                    window.paint_quad(fill(last, self.selection_bg));
                                }
                            }
                        }
                    }
                    Paragraph::Mixed { rows } => {
                        let mut row_y = y;
                        for row in rows {
                            for seg in &row.segments {
                                let seg_len = seg.line.len();
                                let seg_end = seg.start + seg_len;
                                if sel.end > seg.start && sel.start < seg_end {
                                    let local_start =
                                        sel.start.saturating_sub(seg.start).min(seg_len);
                                    let local_end = sel.end.saturating_sub(seg.start).min(seg_len);
                                    let x0 = seg.x + seg.line.x_for_index(local_start);
                                    let x1 = seg.x + seg.line.x_for_index(local_end);
                                    let rect = Bounds::new(
                                        point(bounds.origin.x + x0, row_y),
                                        size((x1 - x0).max(px(3.0)), row.line_height),
                                    );
                                    window.paint_quad(fill(rect, self.selection_bg));
                                }
                            }
                            row_y += row.line_height;
                        }
                    }
                }
                y += h;
            }
        }

        // 2. Paint each shaped wrapped paragraph.
        let mut y = bounds.origin.y;
        for line in prepaint.lines.iter() {
            match line {
                Paragraph::Wrapped {
                    text, line_height, ..
                } => {
                    let _ = text.paint(
                        point(bounds.origin.x, y),
                        *line_height,
                        TextAlign::Left,
                        None,
                        window,
                        cx,
                    );
                }
                Paragraph::Mixed { rows } => {
                    let mut row_y = y;
                    for row in rows {
                        for seg in &row.segments {
                            let _ = seg.line.paint(
                                point(bounds.origin.x + seg.x, row_y),
                                row.line_height,
                                TextAlign::Left,
                                None,
                                window,
                                cx,
                            );
                        }
                        row_y += row.line_height;
                    }
                }
            }
            y += line.height();
        }

        // 3. Mouse handlers for text selection.
        let text_len = self.text.len();

        if let Some(on_down) = self.on_mouse_down.take() {
            let lines = Arc::clone(&prepaint.lines);
            let hitbox = prepaint.hitbox.clone();
            window.on_mouse_event(move |ev: &MouseDownEvent, phase, window, cx| {
                if phase == gpui::DispatchPhase::Bubble
                    && ev.button == MouseButton::Left
                    && !ev.modifiers.control
                    && hitbox.as_ref().is_some_and(|hb| hb.is_hovered(window))
                {
                    let idx = byte_index_for_point(&lines, bounds.origin, ev.position, text_len);
                    cx.stop_propagation();
                    on_down(idx, ev.click_count, window, cx);
                }
            });
        }

        if self.is_dragging {
            if let Some(on_move) = self.on_mouse_move.take() {
                let lines = Arc::clone(&prepaint.lines);
                window.on_mouse_event(move |ev: &MouseMoveEvent, phase, window, cx| {
                    if phase == gpui::DispatchPhase::Bubble
                        && ev.pressed_button == Some(MouseButton::Left)
                    {
                        let idx =
                            byte_index_for_point(&lines, bounds.origin, ev.position, text_len);
                        cx.stop_propagation();
                        on_move(idx, window, cx);
                    }
                });
            }
            if let Some(on_up) = self.on_mouse_up.take() {
                window.on_mouse_event(move |ev: &MouseUpEvent, phase, window, cx| {
                    if phase == gpui::DispatchPhase::Bubble && ev.button == MouseButton::Left {
                        on_up(window, cx);
                    }
                });
            }
        }
    }
}

#[cfg(test)]
mod tests;
