//! A message's text: styled stretches, hidden spoilers, a selection that the app keeps, and
//! something at the end of its last line.

use std::{any::TypeId, ops::Range};

use xilem::{
    AnyWidgetView, Color, FontWeight, Pod, ViewCtx, WidgetView,
    core::{
        MessageCtx, MessageProxy, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker,
    },
    masonry::{
        accesskit::{Node, Role},
        core::{
            AccessCtx, ArcStr, BrushIndex, ChildrenIds, CursorIcon, EventCtx, LayoutCtx,
            MeasureCtx, PaintCtx, PointerButton, PointerEvent, PropertiesMut, PropertiesRef,
            QueryCtx, RegisterCtx, StyleProperty, Update, UpdateCtx, Widget, WidgetMut, WidgetPod,
            render_text,
        },
        imaging::Painter,
        kurbo::{Affine, Axis, Point, Rect, Size, Vec2},
        layout::{Dim, LenReq, Length, SizeDef},
        parley::{
            Affinity, Cursor, FontContext, Layout, LayoutContext, LineHeight, Selection,
            style::FontStyle,
        },
    },
    style::Style,
    tokio::{task::JoinHandle, time::sleep},
};

use super::dust;
use crate::{
    arrange::whole_size,
    tokens::{Face, Theme},
};

#[cfg(test)]
mod tests;

/// The brushes of [`render_text`], by index; those of single stretches are after them.
const TEXT: usize = 0;
const LINK: usize = 1;
const DIM: usize = 2;
const HIDDEN: usize = 3;
const CODE: usize = 4;
const OWN: usize = 5;

/// How opaque quoted text is.
const DIM_ALPHA: f32 = 0.72;

/// A styled stretch of the text.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StyledRun {
    /// Its bytes.
    pub range: Range<usize>,
    /// Bold.
    pub bold: bool,
    /// As bold as a title.
    pub strong: bool,
    /// Italic.
    pub italic: bool,
    /// Underlined.
    pub underline: bool,
    /// Struck through.
    pub strikethrough: bool,
    /// Dimmed, as in a quote.
    pub dim: bool,
    /// Code, in a fixed-width font.
    pub code: bool,
    /// A link.
    pub link: bool,
    /// A mention or hashtag.
    pub mention: bool,
    /// A spoiler that is still hidden.
    pub hidden: bool,
    /// Its color, if it has one of its own.
    pub color: Option<Color>,
}

/// What the mouse does on the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextEvent {
    /// The left button went down on byte `at`, for the `clicks`th time.
    Press {
        /// The byte under the pointer.
        at: usize,
        /// 2 for a double click.
        clicks: usize,
    },
    /// The pointer is at byte `at` now, the button still down.
    Drag {
        /// The byte under the pointer.
        at: usize,
    },
    /// The button went up.
    Release,
}

/// What a message's text shows.
#[derive(Debug, Clone, PartialEq)]
pub struct MessageText {
    /// The text.
    pub text: ArcStr,
    /// Its styled stretches.
    pub runs: Vec<StyledRun>,
    /// The bytes selected.
    pub selection: Option<Range<usize>>,
}

/// How a text looks where its stretches have no style of their own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// Its font.
    pub face: Face,
    /// Its color.
    pub color: Color,
    /// That of links and mentions.
    pub link: Color,
    /// Links have no line under them.
    pub plain_links: bool,
    /// Hidden spoilers are clouds of dots, not bars.
    pub dust: bool,
    /// Those don't move.
    pub still: bool,
    /// It is as wide as its longest row; without it, a text that is wrapped is as wide as
    /// allowed.
    pub fit: bool,
    /// The font and the color of code; a clear one for that of the text.
    pub code: (Face, Color),
    /// Behind that.
    pub code_bg: Color,
    /// Over hidden spoilers.
    pub bar: Color,
    /// Behind what is selected.
    pub selected: Color,
}

impl Look {
    /// Text in `face` and `color`.
    pub const fn new(face: Face, color: Color, theme: &Theme) -> Self {
        let palette = &theme.palette;
        Self {
            face,
            color,
            link: palette.link_in,
            plain_links: false,
            dust: false,
            still: theme.motion.still,
            fit: true,
            code: (theme.faces.code, palette.code_in),
            code_bg: palette.code_bg,
            bar: palette.spoiler,
            selected: palette.text_selection,
        }
    }

    /// The text of a message, the user's own if `outgoing`: underlined links, bars over what is
    /// hidden, and as wide as allowed when it is wrapped.
    pub fn of_message(outgoing: bool, theme: &Theme) -> Self {
        let palette = &theme.palette;
        let face = theme.faces.message;
        let line = (f64::from(face.size) * theme.spacing.message_line).round();
        let color = theme.controls.bubble(outgoing).foreground;
        let look = Self::new(
            face.in_lines(line as f32),
            color.unwrap_or(palette.text_primary),
            theme,
        );
        let look = Self { fit: false, ..look };
        if outgoing {
            Self {
                link: palette.link_out,
                code: (theme.faces.code, palette.code_out),
                ..look
            }
        } else {
            look
        }
    }
}

/// What a text ends with: at the end of its last line, or under that if there is no room.
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct End<State: 'static, Action: 'static = ()> {
    /// It.
    pub view: Box<AnyWidgetView<State, Action>>,
    /// Between the line and it.
    pub gap: f64,
    /// How far it is out of the text, to the right and to the bottom.
    pub out: Vec2,
}

type Contexts<'a> = (&'a mut FontContext, &'a mut LayoutContext<BrushIndex>);

/// What is at the end of a text.
struct Ending {
    child: WidgetPod<dyn Widget>,
    gap: f64,
    out: Vec2,
}

/// Widget of [`message_text`].
pub struct MessageTextWidget {
    content: MessageText,
    look: Look,
    end: Option<Ending>,
    layout: Option<Layout<BrushIndex>>,
    /// What the lines are wrapped at now, which measuring changes.
    wrapped_at: Option<f32>,
    /// What the widget was laid out with.
    width: f32,
    /// The byte the last drag was reported for.
    dragged_to: Option<usize>,
    /// The mouse does nothing on it.
    still: bool,
    /// How often its clouds moved.
    steps: u32,
}

impl MessageTextWidget {
    fn new(content: MessageText, look: Look) -> Self {
        Self {
            content,
            look,
            end: None,
            layout: None,
            wrapped_at: None,
            width: 0.0,
            dragged_to: None,
            still: false,
            steps: 0,
        }
    }

    /// What it says.
    pub fn words(&self) -> &str {
        &self.content.text
    }

    fn set_content(this: &mut WidgetMut<'_, Self>, content: &MessageText) {
        let widget = &mut *this.widget;
        if widget.content.text != content.text || widget.content.runs != content.runs {
            widget.layout = None;
            this.ctx.request_layout();
        }
        widget.content = content.clone();
        this.ctx.request_render();
    }

    fn end_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> Option<WidgetMut<'t, dyn Widget>> {
        let end = this.widget.end.as_mut()?;
        Some(this.ctx.get_mut(&mut end.child))
    }

    /// The text wrapped at `width`, or not at all.
    fn wrap(&mut self, (fonts, context): Contexts<'_>, width: Option<f32>) -> &Layout<BrushIndex> {
        let (content, look) = (&self.content, &self.look);
        let is_new = self.layout.is_none();
        let layout = self.layout.get_or_insert_with(|| {
            let mut builder = context.ranged_builder(fonts, &content.text, 1.0, true);
            let face = look.face;
            builder.push_default(StyleProperty::FontFamily(face.family()));
            builder.push_default(StyleProperty::FontSize(face.size));
            builder.push_default(StyleProperty::FontWeight(face.weight));
            if let Some(line) = face.line {
                builder.push_default(StyleProperty::LineHeight(LineHeight::Absolute(line)));
            }
            builder.push_default(StyleProperty::Brush(BrushIndex(TEXT)));
            for (at, run) in content.runs.iter().enumerate() {
                for style in styles(run, OWN + at, look) {
                    builder.push(style, run.range.clone());
                }
            }
            builder.build(&content.text)
        });
        if is_new || self.wrapped_at != width {
            layout.break_all_lines(width);
            self.wrapped_at = width;
        }
        layout
    }

    /// How large it is where it may be `width` wide, with something as large as `end` there.
    fn size(&mut self, contexts: Contexts<'_>, width: Option<f32>, end: Option<Size>) -> Size {
        let written = self.content.text.split('\n').count();
        let gap = self.end.as_ref().map_or(0.0, |end| end.gap);
        let fit = self.look.fit;
        let widest = width.map_or(f64::INFINITY, f64::from);
        let layout = self.wrap(contexts, width);
        let mut size = Size::new(layout.width().into(), layout.height().into());
        if let Some(end) = end {
            let last = layout
                .len()
                .checked_sub(1)
                .and_then(|last| layout.get(last));
            let last = last.map_or(0.0, |line| {
                let line = line.metrics();
                f64::from(line.advance - line.hanging_advance)
            });
            let beside = last + gap + end.width;
            if beside <= widest {
                size.width = size.width.max(beside);
            } else {
                size.width = size.width.max(end.width);
                size.height += end.height;
            }
        }
        // Whole pixels, for a text a little too narrow has one line more
        size.width = size.width.ceil().min(widest);
        if !fit && layout.len() > written && widest.is_finite() {
            size.width = widest;
        }
        size
    }

    /// Where bytes `range` are, line by line.
    fn rects(layout: &Layout<BrushIndex>, range: &Range<usize>) -> Vec<Rect> {
        let at = |byte| Cursor::from_byte_index(layout, byte, Affinity::Downstream);
        Selection::new(at(range.start), at(range.end))
            .geometry(layout)
            .into_iter()
            .map(|(rect, _)| Rect::new(rect.x0, rect.y0, rect.x1, rect.y1))
            .collect()
    }
}

/// The styles of the stretch of `run`, whose own color has the index `own`.
fn styles(run: &StyledRun, own: usize, look: &Look) -> Vec<StyleProperty> {
    let (code, code_color) = look.code;
    let brush = if run.hidden {
        HIDDEN
    } else if run.color.is_some() {
        own
    } else if run.link || run.mention {
        LINK
    } else if run.code && code_color.components[3] > 0.0 {
        CODE
    } else if run.dim {
        DIM
    } else {
        TEXT
    };
    let underline = run.underline || (run.link && !look.plain_links);
    [
        Some(StyleProperty::Brush(BrushIndex(brush))),
        run.bold
            .then_some(StyleProperty::FontWeight(FontWeight::BOLD)),
        run.strong
            .then_some(StyleProperty::FontWeight(FontWeight::SEMI_BOLD)),
        run.italic
            .then_some(StyleProperty::FontStyle(FontStyle::Italic)),
        run.code.then(|| StyleProperty::FontFamily(code.family())),
        run.code.then_some(StyleProperty::FontSize(code.size)),
        (run.code && !run.bold).then_some(StyleProperty::FontWeight(code.weight)),
        (!run.hidden && underline).then_some(StyleProperty::Underline(true)),
        (!run.hidden && run.strikethrough).then_some(StyleProperty::Strikethrough(true)),
    ]
    .into_iter()
    .flatten()
    .collect()
}

impl Widget for MessageTextWidget {
    type Action = TextEvent;

    fn accepts_pointer_interaction(&self) -> bool {
        !self.still
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        if let Some(end) = &mut self.end {
            ctx.register_child(&mut end.child);
        }
    }

    fn property_changed(&mut self, _ctx: &mut UpdateCtx<'_>, _property_type: TypeId) {}

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if let Update::FontsChanged = event {
            self.layout = None;
            ctx.request_layout();
        }
    }

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        let primary = |button: Option<PointerButton>| {
            button.is_none_or(|button| button == PointerButton::Primary)
        };
        let width = Some(self.width);
        match event {
            // With Ctrl the whole message is meant
            PointerEvent::Down(event) if primary(event.button) && !event.state.modifiers.ctrl() => {
                let point = ctx.local_position(event.state.position);
                let layout = self.wrap(ctx.text_contexts(), width);
                let at = Cursor::from_point(layout, point.x as f32, point.y as f32).index();
                self.dragged_to = Some(at);
                ctx.capture_pointer();
                ctx.set_handled();
                ctx.submit_action::<TextEvent>(TextEvent::Press {
                    at,
                    clicks: usize::from(event.state.count),
                });
            }
            PointerEvent::Move(event) if ctx.is_active() => {
                let point = ctx.local_position(event.current.position);
                let layout = self.wrap(ctx.text_contexts(), width);
                let at = Cursor::from_point(layout, point.x as f32, point.y as f32).index();
                ctx.set_handled();
                if self.dragged_to.replace(at) != Some(at) {
                    ctx.submit_action::<TextEvent>(TextEvent::Drag { at });
                }
            }
            PointerEvent::Up(_) | PointerEvent::Cancel(_) if ctx.is_active() => {
                ctx.set_handled();
                ctx.submit_action::<TextEvent>(TextEvent::Release);
            }
            _ => {}
        }
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        let width = match (axis, len_req) {
            (Axis::Horizontal, LenReq::FitContent(space)) => Some(space),
            (Axis::Horizontal, LenReq::MinContent) => Some(Length::ZERO),
            (Axis::Horizontal, LenReq::MaxContent) => None,
            (Axis::Vertical, LenReq::MinContent) => cross_length.or(Some(Length::ZERO)),
            (Axis::Vertical, _) => cross_length,
        };
        let end = self.end.as_mut().map(|end| {
            let whole = whole_size(ctx, &mut end.child);
            Size::new(whole.width - end.out.x, whole.height - end.out.y)
        });
        let width = width.map(|width| width.get() as f32);
        let size = self.size(ctx.text_contexts(), width, end);
        Length::px(match axis {
            Axis::Horizontal => size.width,
            Axis::Vertical => size.height,
        })
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        self.width = size.width as f32;
        let layout = self.wrap(ctx.text_contexts(), Some(size.width as f32));
        let baseline = |line: usize| layout.get(line).map(|l| f64::from(l.metrics().baseline));
        if let (Some(first), Some(last)) = (baseline(0), baseline(layout.len().saturating_sub(1))) {
            ctx.set_baselines(first, last);
        }
        if let Some(end) = &mut self.end {
            let whole = whole_size(ctx, &mut end.child);
            let whole = ctx.compute_size(&mut end.child, SizeDef::fixed(whole), whole.into());
            ctx.run_layout(&mut end.child, whole);
            let corner = (size.to_vec2() + end.out - whole.to_vec2()).to_point();
            ctx.place_child(&mut end.child, corner);
        }
    }

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let width = Some(self.width);
        self.wrap(ctx.text_contexts(), width);
        let Some(layout) = &self.layout else {
            return;
        };
        let (look, runs) = (&self.look, &self.content.runs);
        let mut fill = |range: &Range<usize>, color: Color| {
            for rect in Self::rects(layout, range) {
                painter.fill(rect, color).draw();
            }
        };
        for run in runs {
            if run.hidden && !look.dust {
                fill(&run.range, look.bar);
            } else if run.code && !run.hidden {
                fill(&run.range, look.code_bg);
            }
        }
        if let Some(selection) = &self.content.selection {
            fill(selection, look.selected);
        }
        let mut brushes = [look.color; OWN].to_vec();
        brushes[LINK] = look.link;
        brushes[DIM] = look.color.multiply_alpha(DIM_ALPHA);
        brushes[HIDDEN] = Color::TRANSPARENT;
        (_, brushes[CODE]) = look.code;
        brushes.extend(runs.iter().map(|run| run.color.unwrap_or(look.color)));
        let brushes: Vec<_> = brushes.into_iter().map(Into::into).collect();
        render_text(painter, Affine::IDENTITY, layout, &brushes, true);
        for run in runs.iter().filter(|run| run.hidden && look.dust) {
            for place in Self::rects(layout, &run.range) {
                dust::paint(place, look.color, self.steps, painter);
            }
        }
    }

    fn get_cursor(&self, _ctx: &QueryCtx<'_>, _pos: Point) -> CursorIcon {
        CursorIcon::Text
    }

    fn accessibility_role(&self) -> Role {
        Role::Label
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        node.set_value(self.content.text.to_string());
    }

    fn children_ids(&self) -> ChildrenIds {
        self.end.iter().map(|end| end.child.id()).collect()
    }

    fn get_debug_text(&self) -> Option<String> {
        Some(self.content.text.to_string())
    }
}

/// View of [`message_text`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct MessageTextView<F, State: 'static, Action: 'static> {
    content: MessageText,
    look: Look,
    end: Option<End<State, Action>>,
    on_event: F,
    still: bool,
}

impl<F, State: 'static, Action: 'static> MessageTextView<F, State, Action> {
    /// What it ends with.
    pub fn ends_with(self, end: Option<End<State, Action>>) -> Self {
        Self { end, ..self }
    }

    /// Whether some of it is hidden by clouds that move.
    fn has_clouds(&self) -> bool {
        self.look.dust && !self.look.still && self.content.runs.iter().any(|run| run.hidden)
    }
}

/// A message's text. `on_event` hears of the mouse, and answers by changing the selection.
pub fn message_text<F, State, Action>(
    content: MessageText,
    look: Look,
    on_event: F,
) -> MessageTextView<F, State, Action>
where
    F: Fn(&mut State, TextEvent) -> Action + Send + Sync + 'static,
    State: 'static,
    Action: 'static,
{
    MessageTextView {
        content,
        look,
        end: None,
        on_event,
        still: false,
    }
}

/// What the mouse does on a text that can't be selected.
type Unheard<State> = fn(&mut State, TextEvent);

/// A text with styled stretches that the mouse does nothing on.
pub fn still_text<State: 'static>(
    text: impl Into<ArcStr>,
    runs: Vec<StyledRun>,
    look: Look,
) -> MessageTextView<Unheard<State>, State, ()> {
    let content = MessageText {
        text: text.into(),
        runs,
        selection: None,
    };
    let unheard: Unheard<State> = |_, _| ();
    let words = message_text(content, look, unheard);
    MessageTextView {
        still: true,
        ..words
    }
}

/// `words` in `face`, the first `part` of them like that bold. They can't be selected.
pub fn partly_strong<State: 'static>(
    words: &str,
    part: &str,
    (face, color): (Face, Color),
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    let part = Some(part).filter(|part| !part.is_empty());
    let at = part.and_then(|part| Some((words.find(part)?, part.len())));
    let strong = at.map(|(at, len)| StyledRun {
        range: at..at + len,
        strong: true,
        ..StyledRun::default()
    });
    let look = Look::new(face, color, &theme);
    still_text(words, strong.into_iter().collect(), look).width(Dim::Stretch)
}

/// Its clouds move on.
#[derive(Debug)]
struct Step;

/// What is at its end, in the path of a message to that.
const END: ViewId = ViewId::new(0);

type AnyState<State, Action> =
    <Box<AnyWidgetView<State, Action>> as View<State, Action, ViewCtx>>::ViewState;

/// What a [`MessageTextView`] keeps.
#[doc(hidden)]
pub struct TextState<State: 'static, Action: 'static> {
    end: Option<AnyState<State, Action>>,
    clouds: Option<JoinHandle<()>>,
}

/// Tells the text that is built now to move its clouds, from time to time.
fn moves(ctx: &mut ViewCtx) -> JoinHandle<()> {
    let proxy = MessageProxy::new(ctx.proxy(), ctx.view_path().into());
    ctx.runtime().spawn(async move {
        loop {
            sleep(dust::STEP).await;
            if proxy.message(Step).is_err() {
                return;
            }
        }
    })
}

impl<State: 'static, Action: 'static> End<State, Action> {
    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Ending, AnyState<State, Action>) {
        let (child, state) = ctx.with_id(END, |ctx| self.view.build(ctx, app_state));
        let ending = Ending {
            child: child.new_widget.erased().to_pod(),
            gap: self.gap,
            out: self.out,
        };
        (ending, state)
    }
}

impl<F, State: 'static, Action: 'static> ViewMarker for MessageTextView<F, State, Action> {}

impl<F, State, Action> View<State, Action, ViewCtx> for MessageTextView<F, State, Action>
where
    F: Fn(&mut State, TextEvent) -> Action + Send + Sync + 'static,
    State: 'static,
    Action: 'static,
{
    type Element = Pod<MessageTextWidget>;
    type ViewState = TextState<State, Action>;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let mut widget = MessageTextWidget::new(self.content.clone(), self.look);
        widget.still = self.still;
        let end = self.end.as_ref().map(|end| end.build(ctx, app_state));
        let (ending, end) = end.unzip();
        widget.end = ending;
        let clouds = self.has_clouds().then(|| moves(ctx));
        let pod = ctx.with_action_widget(|ctx| ctx.create_pod(widget));
        (pod, TextState { end, clouds })
    }

    fn rebuild(
        &self,
        prev: &Self,
        state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        if self.look != prev.look {
            element.widget.look = self.look;
            element.widget.layout = None;
            element.ctx.request_layout();
            element.ctx.request_render();
        }
        if self.content != prev.content {
            MessageTextWidget::set_content(&mut element, &self.content);
        }
        if self.has_clouds() != state.clouds.is_some() {
            if let Some(clouds) = state.clouds.take() {
                clouds.abort();
            } else {
                state.clouds = Some(moves(ctx));
            }
        }
        match (&self.end, &prev.end, &mut state.end) {
            (Some(end), Some(prev), Some(state)) => {
                if (end.gap, end.out) != (prev.gap, prev.out)
                    && let Some(ending) = &mut element.widget.end
                {
                    (ending.gap, ending.out) = (end.gap, end.out);
                    element.ctx.request_layout();
                }
                if let Some(mut child) = MessageTextWidget::end_mut(&mut element) {
                    ctx.with_id(END, |ctx| {
                        let child = child.downcast();
                        end.view.rebuild(&prev.view, state, ctx, child, app_state);
                    });
                }
            }
            (Some(end), ..) => {
                let (ending, new) = end.build(ctx, app_state);
                (element.widget.end, state.end) = (Some(ending), Some(new));
                element.ctx.children_changed();
            }
            (None, ..) => {
                prev.teardown_end(state, ctx, &mut element);
                if let Some(end) = element.widget.end.take() {
                    element.ctx.remove_child(end.child);
                }
            }
        }
    }

    fn teardown(
        &self,
        state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        if let Some(clouds) = state.clouds.take() {
            clouds.abort();
        }
        self.teardown_end(state, ctx, &mut element);
        ctx.teardown_action_source(element);
    }

    fn message(
        &self,
        state: &mut Self::ViewState,
        message: &mut MessageCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        if message.take_first().is_some() {
            let child = MessageTextWidget::end_mut(&mut element);
            return match (&self.end, &mut state.end, child) {
                (Some(end), Some(state), Some(mut child)) => {
                    end.view
                        .message(state, message, child.downcast(), app_state)
                }
                _ => MessageResult::Stale,
            };
        }
        if message.take_message::<Step>().is_some() {
            element.widget.steps = element.widget.steps.wrapping_add(1);
            element.ctx.request_paint_only();
            return MessageResult::Nop;
        }
        match message.take_message::<TextEvent>() {
            Some(event) => MessageResult::Action((self.on_event)(app_state, *event)),
            None => MessageResult::Stale,
        }
    }
}

impl<F, State: 'static, Action: 'static> MessageTextView<F, State, Action> {
    fn teardown_end(
        &self,
        state: &mut TextState<State, Action>,
        ctx: &mut ViewCtx,
        element: &mut WidgetMut<'_, MessageTextWidget>,
    ) {
        if let (Some(end), Some(mut state), Some(mut child)) = (
            &self.end,
            state.end.take(),
            MessageTextWidget::end_mut(element),
        ) {
            ctx.with_id(END, |ctx| {
                end.view.teardown(&mut state, ctx, child.downcast());
            });
        }
    }
}
