//! Shrink-wrap container with a maximum width (`max_width(430.0, child)`),
//! matching official `tdesktop`'s `st::msgMaxWidth` message bubble sizing.

use std::any::TypeId;
use std::marker::PhantomData;

use xilem::{
    Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, View, ViewMarker},
    masonry::{
        accesskit::{Node, Role},
        core::{
            AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NewWidget, PaintCtx, PropertiesRef,
            RegisterCtx, UpdateCtx, Widget, WidgetMut, WidgetPod,
        },
        imaging::Painter,
        kurbo::{Axis, Point, Size},
        layout::{LayoutSize, LenReq, Length, SizeDef},
    },
};

/// Masonry widget that lets its child shrink-wrap to content width up to `max_width`.
pub struct MaxWidthWidget {
    child: WidgetPod<dyn Widget>,
    max_width: f64,
}

impl MaxWidthWidget {
    /// Creates a new `MaxWidthWidget` wrapping `child`.
    pub fn new(child: NewWidget<impl Widget + ?Sized>, max_width: f64) -> Self {
        Self {
            child: child.erased().to_pod(),
            max_width: max_width.max(1.0),
        }
    }

    /// Updates the maximum width in logical pixels.
    pub fn set_max_width(this: &mut WidgetMut<'_, Self>, max_width: f64) {
        let clamped = max_width.max(1.0);
        if (this.widget.max_width - clamped).abs() > f64::EPSILON {
            this.widget.max_width = clamped;
            this.ctx.request_layout();
        }
    }

    /// Mutable access to the wrapped child widget.
    pub fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.child)
    }
}

impl Widget for MaxWidthWidget {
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
        let max_cap = Length::px(self.max_width);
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
        let bounded = Size::new(size.width.min(self.max_width), size.height);
        let child_size = ctx.compute_size(&mut self.child, SizeDef::fit(bounded), bounded.into());
        ctx.run_layout(&mut self.child, child_size);
        ctx.place_child(&mut self.child, Point::ZERO);
        ctx.derive_baselines(&self.child);
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        _painter: &mut Painter<'_>,
    ) {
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

/// Xilem view wrapping `child` in a [`MaxWidthWidget`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct MaxWidth<V, State, Action> {
    max_width: f64,
    child: V,
    phantom: PhantomData<fn() -> (State, Action)>,
}

/// Constrains `child` to at most `max_width` logical pixels while letting it shrink-wrap.
pub fn max_width<V, State, Action>(max_width: f64, child: V) -> MaxWidth<V, State, Action>
where
    State: 'static,
    Action: 'static,
    V: WidgetView<State, Action>,
{
    MaxWidth {
        max_width,
        child,
        phantom: PhantomData,
    }
}

impl<V, State: 'static, Action> ViewMarker for MaxWidth<V, State, Action> {}

impl<Child, State, Action> View<State, Action, ViewCtx> for MaxWidth<Child, State, Action>
where
    Child: WidgetView<State, Action>,
    State: 'static,
    Action: 'static,
{
    type Element = Pod<MaxWidthWidget>;
    type ViewState = Child::ViewState;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let (child_pod, child_state) = self.child.build(ctx, app_state);
        let pod = ctx.create_pod(MaxWidthWidget::new(child_pod.new_widget, self.max_width));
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
        if (self.max_width - prev.max_width).abs() > f64::EPSILON {
            MaxWidthWidget::set_max_width(&mut element, self.max_width);
        }
        let mut child_mut = MaxWidthWidget::child_mut(&mut element);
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
        let mut child_mut = MaxWidthWidget::child_mut(&mut element);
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
        let mut child_mut = MaxWidthWidget::child_mut(&mut element);
        let child_downcast = child_mut.downcast::<Child::Widget>();
        self.child
            .message(view_state, message, child_downcast, app_state)
    }
}
