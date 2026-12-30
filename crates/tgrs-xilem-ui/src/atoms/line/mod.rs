//! Text in one line, cut where there is no more space, which Masonry's label can't.

use std::{any::TypeId, marker::PhantomData};

use xilem::{
    Color, FontWeight, Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, View, ViewMarker},
    masonry::{
        accesskit::{Node, Role},
        core::{
            AccessCtx, ArcStr, BrushIndex, ChildrenIds, LayoutCtx, MeasureCtx, NoAction, PaintCtx,
            PropertiesMut, PropertiesRef, RegisterCtx, StyleProperty, Update, UpdateCtx, Widget,
            render_text,
        },
        imaging::Painter,
        kurbo::{Affine, Axis, Size},
        layout::{LenReq, Length},
        parley::{FontContext, Layout, LayoutContext, LineHeight},
    },
};

use crate::tokens::Face;

#[cfg(test)]
mod tests;

/// What stands for the rest of a text.
const REST: &str = "…";
/// The height of a line, for each pixel of its text, if the font doesn't say.
const LINE: f32 = 1.25;

/// A part of the text of a [`line`].
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// What it says.
    pub words: ArcStr,
    /// Its color.
    pub color: Color,
    /// It is bold.
    pub strong: bool,
}

impl Part {
    /// `words` in `color`.
    pub fn new(words: impl Into<ArcStr>, color: Color) -> Self {
        Self {
            words: words.into(),
            color,
            strong: false,
        }
    }
}

type Contexts<'a> = (&'a mut FontContext, &'a mut LayoutContext<BrushIndex>);

/// Widget of [`line`].
pub struct LineWidget {
    parts: Vec<Part>,
    face: Face,
    whole: Option<Layout<BrushIndex>>,
    /// What is seen of it where not all of it is, and how wide that may be.
    cut: Option<(f32, Layout<BrushIndex>)>,
}

impl LineWidget {
    pub(crate) fn new(parts: Vec<Part>, face: Face) -> Self {
        Self {
            parts,
            face,
            whole: None,
            cut: None,
        }
    }

    /// All that it says.
    pub fn words(&self) -> String {
        self.parts.iter().map(|part| &*part.words).collect()
    }

    fn forget(&mut self) {
        (self.whole, self.cut) = (None, None);
    }

    /// The text in a line, or its first `end` bytes and what stands for the rest.
    fn shape(&self, (fonts, context): Contexts<'_>, end: Option<usize>) -> Layout<BrushIndex> {
        let mut words = self.words();
        words.truncate(end.unwrap_or(words.len()));
        let mut seen = words.len();
        if end.is_some() {
            seen = words.trim_end().len();
            words.truncate(seen);
            words.push_str(REST);
        }
        let mut builder = context.ranged_builder(fonts, &words, 1.0, true);
        let face = self.face;
        let line = face.line.unwrap_or(face.size * LINE);
        builder.push_default(StyleProperty::FontFamily(face.family()));
        builder.push_default(StyleProperty::FontSize(face.size));
        builder.push_default(StyleProperty::FontWeight(face.weight));
        builder.push_default(StyleProperty::LineHeight(LineHeight::Absolute(line)));
        builder.push_default(StyleProperty::Brush(BrushIndex(0)));
        let mut from = 0;
        for (at, part) in self.parts.iter().enumerate() {
            let to = from + part.words.len();
            // What stands for the rest looks as what is before it
            let to = if to < seen { to } else { words.len() };
            if part.strong {
                builder.push(StyleProperty::FontWeight(FontWeight::SEMI_BOLD), from..to);
            }
            builder.push(StyleProperty::Brush(BrushIndex(at)), from..to);
            from = to;
            if from >= seen {
                break;
            }
        }
        let mut layout = builder.build(&words);
        layout.break_all_lines(None);
        layout
    }

    fn whole(&mut self, contexts: Contexts<'_>) -> &Layout<BrushIndex> {
        if self.whole.is_none() {
            self.whole = Some(self.shape(contexts, None));
        }
        self.whole.as_ref().expect("it was made")
    }

    /// Cuts the text if it is wider than `width`.
    fn fit(&mut self, (fonts, context): Contexts<'_>, width: f32) {
        /// Sizes are rounded.
        const SLACK: f32 = 0.1;

        if self.whole((fonts, context)).width() <= width + SLACK {
            self.cut = None;
            return;
        }
        if self.cut.as_ref().is_some_and(|(of, _)| *of == width) {
            return;
        }
        let mut room = width - self.shape((fonts, context), Some(0)).width();
        let mut end = 0;
        let whole = self.whole((fonts, context));
        'all: for line in whole.lines() {
            for run in line.runs() {
                for cluster in run.clusters() {
                    room -= cluster.advance();
                    if room < 0.0 {
                        break 'all;
                    }
                    end = cluster.text_range().end;
                }
            }
        }
        self.cut = Some((width, self.shape((fonts, context), Some(end))));
    }
}

impl Widget for LineWidget {
    type Action = NoAction;

    fn accepts_pointer_interaction(&self) -> bool {
        false
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn property_changed(&mut self, _ctx: &mut UpdateCtx<'_>, _property_type: TypeId) {}

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if let Update::FontsChanged = event {
            self.forget();
            ctx.request_layout();
        }
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        let whole = self.whole(ctx.text_contexts());
        match (axis, len_req) {
            (Axis::Vertical, _) => Length::px(whole.height().into()),
            (Axis::Horizontal, LenReq::MinContent) => Length::ZERO,
            (Axis::Horizontal, LenReq::MaxContent) => Length::px(whole.width().into()),
            (Axis::Horizontal, LenReq::FitContent(space)) => {
                Length::px(whole.width().into()).min(space)
            }
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        self.fit(ctx.text_contexts(), size.width as f32);
        let line = self.whole.as_ref().and_then(|whole| whole.get(0));
        if let Some(line) = line {
            let baseline = f64::from(line.metrics().baseline);
            ctx.set_baselines(baseline, baseline);
        }
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let cut = self.cut.as_ref().map(|(_, cut)| cut);
        if let Some(seen) = cut.or(self.whole.as_ref()) {
            let brushes: Vec<_> = self.parts.iter().map(|part| part.color.into()).collect();
            render_text(painter, Affine::IDENTITY, seen, &brushes, true);
        }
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
        node.set_value(self.words());
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }

    fn get_debug_text(&self) -> Option<String> {
        Some(self.words())
    }
}

/// View of [`line`].
struct LineView<State> {
    parts: Vec<Part>,
    face: Face,
    phantom: PhantomData<fn() -> State>,
}

/// `parts` after each other in one line, cut with "…" where there is no more space.
pub fn line_of<State: 'static>(
    parts: Vec<Part>,
    face: Face,
) -> impl WidgetView<State> + use<State> {
    LineView {
        parts,
        face,
        phantom: PhantomData,
    }
}

/// `words` in one line, cut with "…" where there is no more space.
pub fn line<State: 'static>(
    words: &str,
    face: Face,
    color: Color,
) -> impl WidgetView<State> + use<State> {
    line_of(vec![Part::new(words, color)], face)
}

impl<State: 'static> ViewMarker for LineView<State> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx> for LineView<State> {
    type Element = Pod<LineWidget>;
    type ViewState = ();

    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, Self::ViewState) {
        let widget = LineWidget::new(self.parts.clone(), self.face);
        (ctx.create_pod(widget), ())
    }

    fn rebuild(
        &self,
        prev: &Self,
        (): &mut Self::ViewState,
        _ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        _: &mut State,
    ) {
        if self.parts == prev.parts && self.face == prev.face {
            return;
        }
        let other = |(new, old): (&Part, &Part)| new.words != old.words || new.strong != old.strong;
        let is_other = self.face != prev.face
            || self.parts.len() != prev.parts.len()
            || self.parts.iter().zip(&prev.parts).any(other);
        element.widget.parts.clone_from(&self.parts);
        element.widget.face = self.face;
        if is_other {
            element.widget.forget();
            element.ctx.request_layout();
        }
        element.ctx.request_render();
    }

    fn teardown(&self, (): &mut Self::ViewState, _: &mut ViewCtx, _: Mut<'_, Self::Element>) {}

    fn message(
        &self,
        (): &mut Self::ViewState,
        _: &mut MessageCtx,
        _: Mut<'_, Self::Element>,
        _: &mut State,
    ) -> MessageResult<Action> {
        MessageResult::Stale
    }
}
