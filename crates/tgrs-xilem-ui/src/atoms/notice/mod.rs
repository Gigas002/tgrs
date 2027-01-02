//! A notice that floats over the window for a while.

use std::{any::TypeId, marker::PhantomData};

use xilem::{
    Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, View, ViewMarker},
    masonry::{
        accesskit::{Node, Role},
        core::{
            AccessCtx, ArcStr, BrushIndex, ChildrenIds, LayoutCtx, MeasureCtx, NoAction, PaintCtx,
            PropertiesMut, PropertiesRef, RegisterCtx, StyleProperty, Update, UpdateCtx, Widget,
            render_text,
        },
        imaging::{GroupRef, Painter},
        kurbo::{Affine, Axis, Insets, Rect, Size, Stroke, Vec2},
        layout::{LenReq, Length},
        parley::{FontContext, Layout, LayoutContext, LineHeight},
        properties::BoxShadow,
    },
};

use crate::{coming::Coming, tokens::Theme};

/// The widest it gets.
const WIDTH: f64 = 480.0;
/// The least there is between it and the edges beside it.
const BESIDE: f64 = 13.0;
/// How many seconds it needs to come, and to go, if it fades.
const FADE: [f64; 2] = [0.2, 1.0];
/// Where its shadow is, and how wide that is blurred.
const SHADOW: (Vec2, f64) = (Vec2::new(0.0, 2.0), 12.0);

/// What a notice says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// Its words.
    pub words: ArcStr,
    /// They tell what went wrong.
    pub failed: bool,
}

/// Widget of [`notice`]: everything of it is its own, to fade as one.
pub struct NoticeWidget {
    /// What it says, or said before it went.
    says: Option<Notice>,
    coming: Coming,
    theme: Theme,
    /// Its words, and how wide they may be.
    lines: Option<(Layout<BrushIndex>, f32)>,
}

impl NoticeWidget {
    fn new(says: Option<Notice>, theme: Theme) -> Self {
        let mut widget = Self {
            says: None,
            coming: Coming::default(),
            theme,
            lines: None,
        };
        widget.says(says, false);
        widget
    }

    /// Says something else from now on, `at_once` or as the theme says, or nothing; whether it
    /// moves.
    fn says(&mut self, says: Option<Notice>, at_once: bool) -> bool {
        let motion = self.theme.motion;
        let at_once = at_once || motion.still || !motion.fading_notices;
        let moves = self.coming.turn(says.is_some(), at_once);
        if says.is_some() || !self.coming.is_seen() {
            self.says = says;
            self.lines = None;
        }
        moves
    }

    /// Between its words and its edges.
    fn padding(&self) -> Size {
        let sizes = self.theme.spacing;
        Size::new(sizes.toast_x, sizes.toast_y)
    }

    /// How large it is where there is that much `space` from one side to the other.
    fn size(
        &mut self,
        fonts: (&mut FontContext, &mut LayoutContext<BrushIndex>),
        space: f64,
    ) -> Size {
        let Some(says) = &self.says else {
            return Size::ZERO;
        };
        let around = 2.0 * self.padding();
        let widest = ((space - 2.0 * BESIDE).min(WIDTH) - around.width).max(0.0) as f32;
        let is_new = self.lines.is_none();
        let (lines, width) = self.lines.get_or_insert_with(|| {
            let face = self.theme.text(self.theme.typography.small);
            let (fonts, layouts) = fonts;
            let mut builder = layouts.ranged_builder(fonts, &says.words, 1.0, true);
            builder.push_default(StyleProperty::FontFamily(face.family()));
            builder.push_default(StyleProperty::FontSize(face.size));
            builder.push_default(StyleProperty::FontWeight(face.weight));
            if let Some(line) = face.line {
                builder.push_default(StyleProperty::LineHeight(LineHeight::Absolute(line)));
            }
            builder.push_default(StyleProperty::Brush(BrushIndex(0)));
            (builder.build(&says.words), widest)
        });
        if is_new || *width != widest {
            lines.break_all_lines(Some(widest));
            *width = widest;
        }
        let words = Size::new(lines.width().into(), lines.height().into());
        words.ceil() + around + Size::new(2.0 * BESIDE, 0.0)
    }
}

impl Widget for NoticeWidget {
    type Action = NoAction;

    /// What is behind it can still be pressed.
    fn accepts_pointer_interaction(&self) -> bool {
        false
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn property_changed(&mut self, _ctx: &mut UpdateCtx<'_>, _property_type: TypeId) {}

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if let Update::WidgetAdded = event {
            ctx.request_anim_frame();
        }
    }

    fn on_anim_frame(
        &mut self,
        ctx: &mut UpdateCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        interval: u64,
    ) {
        if self.coming.advance(interval as f64 * 1e-9, FADE) {
            ctx.request_anim_frame();
        }
        ctx.request_paint_only();
        if !self.coming.is_seen() && self.says.take().is_some() {
            self.lines = None;
            ctx.request_layout();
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
        let space = match (axis, len_req) {
            (Axis::Horizontal, LenReq::FitContent(space)) => space.get(),
            (Axis::Horizontal, LenReq::MinContent) => 0.0,
            (Axis::Horizontal, LenReq::MaxContent) => f64::INFINITY,
            (Axis::Vertical, _) => cross_length.map_or(f64::INFINITY, Length::get),
        };
        let size = self.size(ctx.text_contexts(), space);
        Length::px(match axis {
            Axis::Horizontal => size.width,
            Axis::Vertical => size.height,
        })
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        self.size(ctx.text_contexts(), size.width);
        ctx.set_paint_insets(Insets::uniform(SHADOW.1 + SHADOW.0.y));
    }

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let (Some(says), Some((lines, _))) = (&self.says, &self.lines) else {
            return;
        };
        let (palette, part) = (self.theme.palette, self.coming.part() as f32);
        let (fill, color) = if says.failed {
            (palette.toast_error, palette.toast_error_text)
        } else {
            (palette.toast, palette.toast_text)
        };
        let whole = ctx.border_box();
        let place = Rect::new(whole.x0 + BESIDE, whole.y0, whole.x1 - BESIDE, whole.y1);
        let radius = self.theme.spacing.toast_radius;
        let shadow = BoxShadow::new(palette.toast_shadow, SHADOW.0.to_point());
        let shadow = shadow.blur(Length::px(SHADOW.1));
        if part < 1.0 {
            painter.push_group(GroupRef::opacity(part));
        }
        shadow.paint(painter, Affine::IDENTITY, place.to_rounded_rect(radius));
        // A border is all inside
        let line = place.inset(-0.5).to_rounded_rect((radius - 0.5).max(0.0));
        painter.fill(line, fill).draw();
        painter
            .stroke(line, &Stroke::new(1.0), palette.toast_border)
            .draw();
        let words = place.origin() + self.padding().to_vec2();
        render_text(
            painter,
            Affine::translate(words.to_vec2()),
            lines,
            &[color.into()],
            true,
        );
        if part < 1.0 {
            painter.pop_group();
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::Status
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        if let Some(says) = &self.says {
            node.set_value(says.words.to_string());
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }

    fn get_debug_text(&self) -> Option<String> {
        self.says.as_ref().map(|says| says.words.to_string())
    }
}

struct NoticeView<State> {
    says: Option<Notice>,
    theme: Theme,
    phantom: PhantomData<fn() -> State>,
}

/// What it `says` over whatever is behind it, which can still be pressed. To fade it has to be
/// there while it says nothing, too.
pub fn notice<State: 'static>(
    says: Option<Notice>,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    NoticeView {
        says,
        theme,
        phantom: PhantomData,
    }
}

impl<State: 'static> ViewMarker for NoticeView<State> {}

impl<State: 'static> View<State, (), ViewCtx> for NoticeView<State> {
    type Element = Pod<NoticeWidget>;
    type ViewState = ();

    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, Self::ViewState) {
        let widget = NoticeWidget::new(self.says.clone(), self.theme);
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
        // It may be at another place then
        let other_look = self.theme != prev.theme;
        if other_look {
            element.widget.theme = self.theme;
            element.widget.lines = None;
            element.ctx.request_layout();
            element.ctx.request_render();
        }
        if self.says != prev.says {
            if element.widget.says(self.says.clone(), other_look) {
                element.ctx.request_anim_frame();
            }
            element.ctx.request_layout();
            element.ctx.request_render();
        }
    }

    fn teardown(&self, (): &mut Self::ViewState, _: &mut ViewCtx, _: Mut<'_, Self::Element>) {}

    fn message(
        &self,
        (): &mut Self::ViewState,
        _: &mut MessageCtx,
        _: Mut<'_, Self::Element>,
        _: &mut State,
    ) -> MessageResult<()> {
        MessageResult::Stale
    }
}
