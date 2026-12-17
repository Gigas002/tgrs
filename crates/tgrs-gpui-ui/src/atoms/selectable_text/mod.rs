//! Wrapped, mouse-selectable text atom for GPUI message bubbles.
//!
//! Supports click-drag character selection, double-click word selection, and
//! triple-click full-text selection while painting crisp selection highlight
//! rectangles across wrapped lines.

use std::{ops::Range, sync::Arc};

use gpui::{
    App, AvailableSpace, Bounds, CursorStyle, Element, ElementId, FontStyle, FontWeight,
    GlobalElementId, Hitbox, HitboxBehavior, Hsla, InspectorElementId, LayoutId, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, SharedString, Size,
    StrikethroughStyle, Style, TextAlign, TextRun, UnderlineStyle, Window, WrappedLine, fill,
    point, px, size,
};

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
    font_size: Pixels,
    line_height: Pixels,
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
            code_bg: gpui::rgba(0x0E162188).into(),
            spoiler_bg: gpui::rgba(0x3D4C5CFF).into(),
            selection_bg,
            font_size: px(14.0),
            line_height: px(20.0),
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

    /// Sets the font size and line height.
    pub fn text_metrics(mut self, font_size: Pixels, line_height: Pixels) -> Self {
        self.font_size = font_size;
        self.line_height = line_height;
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

/// Computes the UTF-8 byte range of the word surrounding `byte_idx`.
pub fn word_bounds_at(text: &str, byte_idx: usize) -> Range<usize> {
    if text.is_empty() {
        return 0..0;
    }
    let clamped = clamp_char_boundary(text, byte_idx);
    let mut start = clamped;
    while start > 0 {
        let prev = prev_char_boundary(text, start);
        let ch = text[prev..start].chars().next().unwrap_or(' ');
        if ch.is_whitespace() {
            break;
        }
        start = prev;
    }
    let mut end = clamped;
    while end < text.len() {
        let next = next_char_boundary(text, end);
        let ch = text[end..next].chars().next().unwrap_or(' ');
        if ch.is_whitespace() {
            break;
        }
        end = next;
    }
    if start == end && clamped < text.len() {
        end = next_char_boundary(text, clamped);
    }
    start..end
}

fn clamp_char_boundary(text: &str, mut idx: usize) -> usize {
    idx = idx.min(text.len());
    while idx > 0 && !text.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

fn prev_char_boundary(text: &str, idx: usize) -> usize {
    text[..idx].char_indices().next_back().map_or(0, |(i, _)| i)
}

fn next_char_boundary(text: &str, idx: usize) -> usize {
    text[idx..]
        .chars()
        .next()
        .map_or(text.len(), |c| idx + c.len_utf8())
}

/// Shaped paragraph data carried between layout and paint.
pub struct ShapedParagraph {
    lines: Arc<Vec<(usize, WrappedLine)>>,
    total_height: Pixels,
    hitbox: Option<Hitbox>,
}

impl SelectableText {
    fn shape_for_width(
        &self,
        wrap_width: Option<Pixels>,
        window: &mut Window,
    ) -> (Vec<(usize, WrappedLine)>, Size<Pixels>) {
        let style = window.text_style();
        let font = style.font();
        let mut lines = Vec::new();
        let mut max_w = px(0.0);
        let mut total_h = px(0.0);

        let mut offset = 0usize;
        for part in self.text.split('\n') {
            let line_end = offset + part.len();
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
                        let mut run_font = font.clone();
                        let mut color = self.text_color;
                        let mut background_color = None;
                        let mut underline = None;
                        let mut strikethrough = None;
                        if let Some(st) = maybe_style {
                            if st.bold {
                                run_font.weight = FontWeight::BOLD;
                            }
                            if st.italic {
                                run_font.style = FontStyle::Italic;
                            }
                            if st.code {
                                run_font.family = SharedString::from("monospace");
                                background_color = Some(self.code_bg);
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
                    })
                    .collect()
            };
            let shaped = window
                .text_system()
                .shape_text(
                    SharedString::from(part.to_owned()),
                    self.font_size,
                    &runs,
                    wrap_width,
                    None,
                )
                .ok()
                .and_then(|mut v| v.pop());
            if let Some(wl) = shaped {
                let sz = wl.size(self.line_height);
                max_w = max_w.max(sz.width);
                total_h += sz.height.max(self.line_height);
                lines.push((offset, wl));
            } else {
                total_h += self.line_height;
            }
            offset += part.len() + 1;
        }
        (lines, size(max_w, total_h.max(self.line_height)))
    }
}

fn byte_index_for_point(
    lines: &[(usize, WrappedLine)],
    origin: Point<Pixels>,
    pos: Point<Pixels>,
    line_height: Pixels,
    text_len: usize,
) -> usize {
    let mut y = origin.y;
    for (idx, (base_offset, wl)) in lines.iter().enumerate() {
        let sz = wl.size(line_height);
        let h = sz.height.max(line_height);
        let is_last = idx + 1 == lines.len();
        if pos.y < y + h || is_last {
            let rel = point((pos.x - origin.x).max(px(0.0)), (pos.y - y).max(px(0.0)));
            let local = wl
                .closest_index_for_position(rel, line_height)
                .unwrap_or_else(|e| e);
            return (*base_offset + local).min(text_len);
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
        let mut style = Style::default();
        style.size.width = gpui::relative(1.0).into();

        let text = self.text.clone();
        let text_color = self.text_color;
        let accent_color = self.accent_color;
        let code_bg = self.code_bg;
        let spoiler_bg = self.spoiler_bg;
        let selection_bg = self.selection_bg;
        let font_size = self.font_size;
        let line_height = self.line_height;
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
                    font_size,
                    line_height,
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

        // 1. Paint selection highlight rectangles across wrapped lines.
        if let Some(sel) = &self.selection
            && sel.start < sel.end
        {
            let mut y = bounds.origin.y;
            for (base_offset, wl) in prepaint.lines.iter() {
                let part_len = wl.len();
                let part_end = *base_offset + part_len;
                let sz = wl.size(self.line_height);
                let h = sz.height.max(self.line_height);
                if sel.end > *base_offset && sel.start < part_end {
                    let local_start = sel.start.saturating_sub(*base_offset).min(part_len);
                    let local_end = sel.end.saturating_sub(*base_offset).min(part_len);
                    if let (Some(p0), Some(p1)) = (
                        wl.position_for_index(local_start, self.line_height),
                        wl.position_for_index(local_end, self.line_height),
                    ) {
                        if (p0.y - p1.y).abs() < px(1.0) {
                            let rect = Bounds::new(
                                point(bounds.origin.x + p0.x, y + p0.y),
                                size((p1.x - p0.x).max(px(3.0)), self.line_height),
                            );
                            window.paint_quad(fill(rect, self.selection_bg));
                        } else {
                            // Multi-line selection within one wrapped paragraph:
                            // first line from p0.x to right edge, middle full lines, last line to p1.x.
                            let w_full = bounds.size.width;
                            let first = Bounds::new(
                                point(bounds.origin.x + p0.x, y + p0.y),
                                size((w_full - p0.x).max(px(4.0)), self.line_height),
                            );
                            window.paint_quad(fill(first, self.selection_bg));
                            let mut mid_y = p0.y + self.line_height;
                            while mid_y + px(1.0) < p1.y {
                                let mid = Bounds::new(
                                    point(bounds.origin.x, y + mid_y),
                                    size(w_full, self.line_height),
                                );
                                window.paint_quad(fill(mid, self.selection_bg));
                                mid_y += self.line_height;
                            }
                            let last = Bounds::new(
                                point(bounds.origin.x, y + p1.y),
                                size(p1.x.max(px(4.0)), self.line_height),
                            );
                            window.paint_quad(fill(last, self.selection_bg));
                        }
                    }
                }
                y += h;
            }
        }

        // 2. Paint each shaped wrapped paragraph.
        let mut y = bounds.origin.y;
        for (_, wl) in prepaint.lines.iter() {
            let sz = wl.size(self.line_height);
            let h = sz.height.max(self.line_height);
            let _ = wl.paint(
                point(bounds.origin.x, y),
                self.line_height,
                TextAlign::Left,
                None,
                window,
                cx,
            );
            y += h;
        }

        // 3. Mouse handlers for text selection.
        let line_height = self.line_height;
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
                    let idx = byte_index_for_point(
                        &lines,
                        bounds.origin,
                        ev.position,
                        line_height,
                        text_len,
                    );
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
                        let idx = byte_index_for_point(
                            &lines,
                            bounds.origin,
                            ev.position,
                            line_height,
                            text_len,
                        );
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
