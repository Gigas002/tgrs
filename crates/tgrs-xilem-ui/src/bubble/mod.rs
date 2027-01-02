//! What a message is in: as wide as what is in it, up to a width, and with a corner of its
//! own at who wrote it or a tip there, which no property of Masonry can say.

use std::any::TypeId;
use std::marker::PhantomData;

use xilem::{
    Color, Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, View, ViewMarker},
    masonry::{
        accesskit::{Node, Role},
        core::{
            AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NewWidget, PaintCtx, PropertiesRef,
            RegisterCtx, UpdateCtx, Widget, WidgetMut, WidgetPod,
        },
        imaging::Painter,
        kurbo::{Affine, Axis, BezPath, Insets, Point, RoundedRectRadii, Size, Stroke},
        layout::{LayoutSize, LenReq, Length, SizeDef},
    },
};

/// How large the tip of a bubble is.
const TIP: Size = Size::new(6.0, 10.0);

/// The side of a bubble that its tip stands out of, at its bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tip {
    /// That of what others wrote.
    Left,
    /// That of the user's own.
    Right,
}

impl Tip {
    /// The tip of a bubble as large as `size`.
    fn path(self, size: Size) -> BezPath {
        const RIGHT: &str = "M0 0C.4 4.2 2 7.2 5.7 8.8 6.3 9.1 6.1 10 5.4 10H0z";
        const LEFT: &str = "M6 0C5.6 4.2 4 7.2 .3 8.8-.3 9.1-.1 10 .6 10H6z";

        let (path, left) = match self {
            Self::Left => (LEFT, -TIP.width),
            Self::Right => (RIGHT, size.width),
        };
        let path = BezPath::from_svg(path).expect("the paths can be read");
        Affine::translate((left, size.height - TIP.height)) * path
    }
}

/// What a bubble looks like.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    /// The widest it gets.
    pub max_width: f64,
    /// Its corners, from the top left one clockwise.
    pub corners: [f64; 4],
    /// Behind what is in it.
    pub background: Color,
    /// The width and the color of its border.
    pub border: (f64, Color),
    /// What shows who wrote it, if that isn't one of the corners.
    pub tip: Option<Tip>,
}

/// Widget of [`bubble`].
pub struct BubbleWidget {
    child: WidgetPod<dyn Widget>,
    shape: Shape,
}

impl BubbleWidget {
    fn new(child: NewWidget<impl Widget + ?Sized>, shape: Shape) -> Self {
        Self {
            child: child.erased().to_pod(),
            shape,
        }
    }

    fn max_width(&self) -> f64 {
        self.shape.max_width.max(1.0)
    }

    fn set_shape(this: &mut WidgetMut<'_, Self>, shape: Shape) {
        this.widget.shape = shape;
        this.ctx.request_layout();
        this.ctx.request_render();
    }

    fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.child)
    }
}

impl Widget for BubbleWidget {
    type Action = xilem::masonry::core::NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.child);
    }

    fn property_changed(&mut self, _ctx: &mut UpdateCtx<'_>, _property_type: TypeId) {}

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        let max_cap = Length::px(self.max_width());
        match axis {
            Axis::Horizontal => {
                let (bounded_req, limit) = match len_req {
                    LenReq::MinContent => (LenReq::MinContent, max_cap),
                    LenReq::MaxContent => (LenReq::FitContent(max_cap), max_cap),
                    LenReq::FitContent(space) => {
                        let c = space.min(max_cap);
                        (LenReq::FitContent(c), c)
                    }
                };
                let context_size = LayoutSize::maybe(Axis::Vertical, cross_length);
                let child_len = ctx.compute_length(
                    &mut self.child,
                    bounded_req.into(),
                    context_size,
                    Axis::Horizontal,
                    cross_length,
                );
                child_len.min(limit)
            }
            Axis::Vertical => {
                let clamped_cross = cross_length.map(|w| w.min(max_cap));
                let context_size = LayoutSize::maybe(Axis::Horizontal, clamped_cross);
                ctx.compute_length(
                    &mut self.child,
                    len_req.into(),
                    context_size,
                    Axis::Vertical,
                    clamped_cross,
                )
            }
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let bounded = Size::new(size.width.min(self.max_width()), size.height);
        // Buttons under it may be wider than what is in it, which is as wide then
        let whole = SizeDef::fixed(bounded);
        let child_size = ctx.compute_size(&mut self.child, whole, bounded.into());
        ctx.run_layout(&mut self.child, child_size);
        ctx.place_child(&mut self.child, Point::ZERO);
        ctx.derive_baselines(&self.child);
        let beside = |tip| {
            if self.shape.tip == Some(tip) {
                TIP.width
            } else {
                0.0
            }
        };
        ctx.set_paint_insets(Insets::new(beside(Tip::Left), 0.0, beside(Tip::Right), 0.0));
    }

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let [top_left, top_right, bottom_right, bottom_left] = self.shape.corners;
        let (width, color) = self.shape.border;
        // A border is all inside
        let half = width / 2.0;
        let corner = |radius: f64| (radius - half).max(0.0);
        let radii = RoundedRectRadii::new(
            corner(top_left),
            corner(top_right),
            corner(bottom_right),
            corner(bottom_left),
        );
        let area = ctx.border_box().inset(-half).to_rounded_rect(radii);
        painter.fill(area, self.shape.background).draw();
        if width > 0.0 {
            painter.stroke(area, &Stroke::new(width), color).draw();
        }
        if let Some(tip) = self.shape.tip {
            let path = tip.path(ctx.border_box().size());
            painter.fill(path, self.shape.background).draw();
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::GenericContainer
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        _node: &mut Node,
    ) {
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.child.id()])
    }
}

/// View of [`bubble`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct Bubble<V, State, Action> {
    shape: Shape,
    child: V,
    phantom: PhantomData<fn() -> (State, Action)>,
}

/// `child` in a bubble of this `shape`.
pub fn bubble<V, State, Action>(shape: Shape, child: V) -> Bubble<V, State, Action>
where
    State: 'static,
    Action: 'static,
    V: WidgetView<State, Action>,
{
    Bubble {
        shape,
        child,
        phantom: PhantomData,
    }
}

impl<V, State: 'static, Action> ViewMarker for Bubble<V, State, Action> {}

impl<Child, State, Action> View<State, Action, ViewCtx> for Bubble<Child, State, Action>
where
    Child: WidgetView<State, Action>,
    State: 'static,
    Action: 'static,
{
    type Element = Pod<BubbleWidget>;
    type ViewState = Child::ViewState;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let (child_pod, child_state) = self.child.build(ctx, app_state);
        let pod = ctx.create_pod(BubbleWidget::new(child_pod.new_widget, self.shape));
        (pod, child_state)
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        if self.shape != prev.shape {
            BubbleWidget::set_shape(&mut element, self.shape);
        }
        let mut child_mut = BubbleWidget::child_mut(&mut element);
        let child_downcast = child_mut.downcast::<Child::Widget>();
        self.child
            .rebuild(&prev.child, view_state, ctx, child_downcast, app_state);
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        let mut child_mut = BubbleWidget::child_mut(&mut element);
        let child_downcast = child_mut.downcast::<Child::Widget>();
        self.child.teardown(view_state, ctx, child_downcast);
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        let mut child_mut = BubbleWidget::child_mut(&mut element);
        let child_downcast = child_mut.downcast::<Child::Widget>();
        self.child
            .message(view_state, message, child_downcast, app_state)
    }
}
