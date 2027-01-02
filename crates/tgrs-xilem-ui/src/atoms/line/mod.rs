//! Text in one line, cut where there is no more space, which Masonry's label can't.

use std::{any::TypeId, collections::VecDeque, marker::PhantomData, ops::Range};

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

use super::picture::colored;
use crate::tokens::Face;

#[cfg(test)]
mod tests;

/// What stands for the rest of a text.
const REST: &str = "…";
/// The height of a line, for each pixel of its text, if the font doesn't say.
const LINE: f32 = 1.25;

/// A part of the text of a [`line()`].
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

/// What is left out of a text that is too long.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cut {
    /// Its end.
    End,
    /// What is between its beginning and its end.
    Middle,
    /// Nothing: it goes on over what is beside it.
    Nothing,
}

/// Widget of [`line()`].
pub struct LineWidget {
    parts: Vec<Part>,
    face: Face,
    leaves_out: Cut,
    /// The color over it, where it is.
    over: Color,
    whole: Option<Layout<BrushIndex>>,
    /// What is seen of it where not all of it is, and how wide that may be.
    cut: Option<(f32, Layout<BrushIndex>)>,
}

impl LineWidget {
    pub(crate) fn new(parts: Vec<Part>, face: Face) -> Self {
        Self {
            parts,
            face,
            leaves_out: Cut::End,
            over: Color::TRANSPARENT,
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

    /// The text in a line, or what is before and after the bytes `out` of it and what stands for
    /// those.
    fn shape(
        &self,
        (fonts, context): Contexts<'_>,
        out: Option<Range<usize>>,
    ) -> Layout<BrushIndex> {
        let mut words = self.words();
        let mut seen = words.len();
        if let Some(out) = out {
            seen = words[..out.start].trim_end().len();
            words.replace_range(seen..out.end, REST);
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
            // What stands for the rest looks as what is before it, and so does what is after that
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

        let fits = self.whole((fonts, context)).width() <= width + SLACK;
        if fits || self.leaves_out == Cut::Nothing {
            self.cut = None;
            return;
        }
        if self.cut.as_ref().is_some_and(|(of, _)| *of == width) {
            return;
        }
        let all = 0..self.words().len();
        let mut room = width - self.shape((fonts, context), Some(all.clone())).width();
        let leaves_out = self.leaves_out;
        let whole = self.whole((fonts, context));
        let runs = whole.lines().flat_map(|line| line.runs());
        let clusters = runs.flat_map(|run| run.clusters());
        let mut clusters: VecDeque<_> = clusters
            .map(|cluster| (cluster.text_range(), cluster.advance()))
            .collect();
        let mut out = all;
        let mut from_end = false;
        loop {
            let next = if from_end {
                clusters.pop_back()
            } else {
                clusters.pop_front()
            };
            let Some((letter, wide)) = next else {
                break;
            };
            room -= wide;
            if room < 0.0 {
                break;
            }
            if from_end {
                out.end = letter.start;
            } else {
                out.start = letter.end;
            }
            // As many from its end as from its beginning
            from_end = leaves_out == Cut::Middle && !from_end;
        }
        self.cut = Some((width, self.shape((fonts, context), Some(out))));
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
                let whole = Length::px(whole.width().into());
                if self.leaves_out == Cut::Nothing {
                    whole
                } else {
                    whole.min(space)
                }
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
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let cut = self.cut.as_ref().map(|(_, cut)| cut);
        if let Some(seen) = cut.or(self.whole.as_ref()) {
            let brushes: Vec<_> = self.parts.iter().map(|part| part.color.into()).collect();
            // A letter can be larger than its line
            let size = ctx.content_box().size();
            let place = size.to_rect().inflate(size.width, size.height);
            colored(painter, place, self.over, |painter| {
                render_text(painter, Affine::IDENTITY, seen, &brushes, true);
            });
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
    leaves_out: Cut,
    /// The color over it, where it is.
    over: Color,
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
        leaves_out: Cut::End,
        over: Color::TRANSPARENT,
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

/// `words` in one line, with "…" in the middle of them where there is no more space: what a
/// file is called ends with what it is.
pub fn line_with_end<State: 'static>(
    words: &str,
    face: Face,
    color: Color,
) -> impl WidgetView<State> + use<State> {
    LineView {
        parts: vec![Part::new(words, color)],
        face,
        leaves_out: Cut::Middle,
        over: Color::TRANSPARENT,
        phantom: PhantomData,
    }
}

/// An `emoji` as a letter, never cut: one is wider than the picture that is seen of it. The color
/// `over` it is only where it is.
pub fn emoji_letter<State: 'static>(
    emoji: &str,
    face: Face,
    color: Color,
    over: Color,
) -> impl WidgetView<State> + use<State> {
    LineView {
        parts: vec![Part::new(emoji, color)],
        face,
        leaves_out: Cut::Nothing,
        over,
        phantom: PhantomData,
    }
}

impl<State: 'static> ViewMarker for LineView<State> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx> for LineView<State> {
    type Element = Pod<LineWidget>;
    type ViewState = ();

    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, Self::ViewState) {
        let mut widget = LineWidget::new(self.parts.clone(), self.face);
        widget.leaves_out = self.leaves_out;
        widget.over = self.over;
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
        if (&self.parts, self.over) == (&prev.parts, prev.over)
            && (self.face, self.leaves_out) == (prev.face, prev.leaves_out)
        {
            return;
        }
        let other = |(new, old): (&Part, &Part)| new.words != old.words || new.strong != old.strong;
        let is_other = (self.face, self.leaves_out) != (prev.face, prev.leaves_out)
            || self.parts.len() != prev.parts.len()
            || self.parts.iter().zip(&prev.parts).any(other);
        element.widget.parts.clone_from(&self.parts);
        element.widget.face = self.face;
        element.widget.leaves_out = self.leaves_out;
        element.widget.over = self.over;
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
