//! A message's text: styled stretches, hidden spoilers, and a selection that the app keeps.

use std::{any::TypeId, marker::PhantomData, ops::Range};

use xilem::{
    Color, FontWeight, Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, View, ViewMarker},
    masonry::{
        accesskit::{Node, Role},
        core::{
            AccessCtx, ArcStr, BrushIndex, ChildrenIds, CursorIcon, EventCtx, LayoutCtx,
            MeasureCtx, PaintCtx, PointerButton, PointerEvent, PropertiesMut, PropertiesRef,
            QueryCtx, RegisterCtx, StyleProperty, Update, UpdateCtx, Widget, WidgetMut,
            render_text,
        },
        imaging::Painter,
        kurbo::{Affine, Axis, Point, Rect, Size},
        layout::{Dim, LenReq, Length},
        parley::{Affinity, Cursor, Layout, LineHeight, Selection, style::FontStyle},
    },
    style::Style,
};

use crate::tokens::{Face, Theme};

/// The brushes of [`render_text`], by index.
const TEXT: BrushIndex = BrushIndex(0);
const ACCENT: BrushIndex = BrushIndex(1);
const DIM: BrushIndex = BrushIndex(2);
const HIDDEN: BrushIndex = BrushIndex(3);

/// How opaque quoted text is.
const DIM_ALPHA: f32 = 0.72;

/// A styled stretch of the text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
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

/// Widget of [`message_text`].
pub struct MessageTextWidget {
    content: MessageText,
    theme: Theme,
    layout: Option<Layout<BrushIndex>>,
    /// What the lines are wrapped at now, which measuring changes.
    wrapped_at: Option<f32>,
    /// What the widget was laid out with.
    width: f32,
    /// The byte the last drag was reported for.
    dragged_to: Option<usize>,
    /// The mouse does nothing on it.
    still: bool,
}

impl MessageTextWidget {
    fn new(content: MessageText, theme: Theme) -> Self {
        Self {
            content,
            theme,
            layout: None,
            wrapped_at: None,
            width: 0.0,
            dragged_to: None,
            still: false,
        }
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

    /// The text wrapped at `width`, or not at all.
    fn wrap(
        &mut self,
        (fonts, context): (
            &mut xilem::masonry::parley::FontContext,
            &mut xilem::masonry::parley::LayoutContext<BrushIndex>,
        ),
        width: Option<f32>,
    ) -> &Layout<BrushIndex> {
        let (content, theme) = (&self.content, &self.theme);
        let is_new = self.layout.is_none();
        let layout = self.layout.get_or_insert_with(|| {
            let mut builder = context.ranged_builder(fonts, &content.text, 1.0, true);
            let face = theme.faces.message;
            builder.push_default(StyleProperty::FontFamily(face.family()));
            builder.push_default(StyleProperty::FontSize(face.size));
            builder.push_default(StyleProperty::FontWeight(face.weight));
            if let Some(line) = face.line {
                builder.push_default(StyleProperty::LineHeight(LineHeight::Absolute(line)));
            }
            builder.push_default(StyleProperty::Brush(TEXT));
            for run in &content.runs {
                for style in styles(run, theme.faces.code) {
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

/// The styles of `run`'s stretch, with code in the font `code`.
fn styles(run: &StyledRun, code: Face) -> Vec<StyleProperty> {
    let brush = if run.hidden {
        HIDDEN
    } else if run.link || run.mention {
        ACCENT
    } else if run.dim {
        DIM
    } else {
        TEXT
    };
    [
        Some(StyleProperty::Brush(brush)),
        run.bold
            .then_some(StyleProperty::FontWeight(FontWeight::BOLD)),
        run.strong
            .then_some(StyleProperty::FontWeight(FontWeight::SEMI_BOLD)),
        run.italic
            .then_some(StyleProperty::FontStyle(FontStyle::Italic)),
        run.code.then(|| StyleProperty::FontFamily(code.family())),
        run.code.then_some(StyleProperty::FontSize(code.size)),
        (run.code && !run.bold).then_some(StyleProperty::FontWeight(code.weight)),
        (!run.hidden && (run.underline || run.link)).then_some(StyleProperty::Underline(true)),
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

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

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
        let layout = self.wrap(ctx.text_contexts(), width.map(|width| width.get() as f32));
        Length::px(f64::from(match axis {
            Axis::Horizontal => layout.width(),
            Axis::Vertical => layout.height(),
        }))
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        self.width = size.width as f32;
        let layout = self.wrap(ctx.text_contexts(), Some(size.width as f32));
        let baseline = |line: usize| layout.get(line).map(|l| f64::from(l.metrics().baseline));
        if let (Some(first), Some(last)) = (baseline(0), baseline(layout.len().saturating_sub(1))) {
            ctx.set_baselines(first, last);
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
        let palette = &self.theme.palette;
        let mut fill = |range: &Range<usize>, color: Color| {
            for rect in Self::rects(layout, range) {
                painter.fill(rect, color).draw();
            }
        };
        for run in &self.content.runs {
            if run.hidden {
                fill(&run.range, palette.spoiler);
            } else if run.code {
                fill(&run.range, palette.code_bg);
            }
        }
        if let Some(selection) = &self.content.selection {
            fill(selection, palette.text_selection);
        }
        let brushes = [
            palette.text_primary,
            palette.accent_text,
            palette.text_primary.multiply_alpha(DIM_ALPHA),
            Color::TRANSPARENT,
        ];
        render_text(
            painter,
            Affine::IDENTITY,
            layout,
            &brushes.map(Into::into),
            true,
        );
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
        ChildrenIds::new()
    }

    fn get_debug_text(&self) -> Option<String> {
        Some(self.content.text.to_string())
    }
}

/// View of [`message_text`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct MessageTextView<F, State, Action> {
    content: MessageText,
    theme: Theme,
    on_event: F,
    still: bool,
    phantom: PhantomData<fn() -> (State, Action)>,
}

/// A message's text. `on_event` hears of the mouse, and answers by changing the selection.
pub fn message_text<F, State, Action>(
    content: MessageText,
    theme: Theme,
    on_event: F,
) -> MessageTextView<F, State, Action>
where
    F: Fn(&mut State, TextEvent) -> Action + Send + Sync + 'static,
{
    MessageTextView {
        content,
        theme,
        on_event,
        still: false,
        phantom: PhantomData,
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
    let content = MessageText {
        text: words.into(),
        runs: strong.into_iter().collect(),
        selection: None,
    };
    let mut theme = theme;
    (theme.faces.message, theme.palette.text_primary) = (face, color);
    let words = message_text(content, theme, |_: &mut State, _| ());
    MessageTextView {
        still: true,
        ..words
    }
    .width(Dim::Stretch)
}

impl<F, State: 'static, Action> ViewMarker for MessageTextView<F, State, Action> {}

impl<F, State, Action> View<State, Action, ViewCtx> for MessageTextView<F, State, Action>
where
    F: Fn(&mut State, TextEvent) -> Action + Send + Sync + 'static,
    State: 'static,
    Action: 'static,
{
    type Element = Pod<MessageTextWidget>;
    type ViewState = ();

    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, Self::ViewState) {
        let mut widget = MessageTextWidget::new(self.content.clone(), self.theme);
        widget.still = self.still;
        (ctx.with_action_widget(|ctx| ctx.create_pod(widget)), ())
    }

    fn rebuild(
        &self,
        prev: &Self,
        (): &mut Self::ViewState,
        _ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        _: &mut State,
    ) {
        if self.theme != prev.theme {
            element.widget.theme = self.theme;
            element.widget.layout = None;
            element.ctx.request_layout();
            element.ctx.request_render();
        }
        if self.content != prev.content {
            MessageTextWidget::set_content(&mut element, &self.content);
        }
    }

    fn teardown(&self, (): &mut Self::ViewState, _: &mut ViewCtx, _: Mut<'_, Self::Element>) {}

    fn message(
        &self,
        (): &mut Self::ViewState,
        message: &mut MessageCtx,
        _: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        match message.take_message::<TextEvent>() {
            Some(event) => MessageResult::Action((self.on_event)(app_state, *event)),
            None => MessageResult::Stale,
        }
    }
}
