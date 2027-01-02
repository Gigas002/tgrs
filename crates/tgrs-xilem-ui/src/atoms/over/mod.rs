//! Something at a place of the window, over everything that is in the same space, and something
//! that is only there for its room.

use std::{any::TypeId, marker::PhantomData};

use xilem::{
    Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker},
    masonry::{
        accesskit::{Node, Role},
        core::{
            AccessCtx, ChildrenIds, ComposeCtx, LayoutCtx, MeasureCtx, NewWidget, NoAction,
            PaintCtx, PropertiesRef, RegisterCtx, UpdateCtx, Widget, WidgetMut, WidgetPod,
        },
        imaging::Painter,
        kurbo::{Axis, Point, Size},
        layout::{LayoutSize, LenReq, Length, SizeDef},
    },
};

/// Where something is in the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct At {
    /// The point of the window it is at.
    pub point: Point,
    /// What of it is there, from its upper left corner (0) to its lower right one (1).
    pub with: [f64; 2],
}

/// Widget of [`over`] and [`room_of`].
pub struct OverWidget {
    child: WidgetPod<dyn Widget>,
    /// Where it is; or else it is only there for its room.
    at: Option<At>,
    /// How large it is.
    size: Size,
}

impl OverWidget {
    fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.child)
    }
}

impl Widget for OverWidget {
    type Action = NoAction;

    /// What is under it can be reached.
    fn accepts_pointer_interaction(&self) -> bool {
        false
    }

    fn propagates_pointer_interaction(&self) -> bool {
        self.at.is_some()
    }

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
        match (self.at, len_req) {
            (None, _) => {
                let context = LayoutSize::maybe(axis.cross(), cross_length);
                ctx.compute_length(&mut self.child, len_req.into(), context, axis, cross_length)
            }
            // All there is
            (Some(_), LenReq::FitContent(space)) => space,
            (Some(_), LenReq::MinContent | LenReq::MaxContent) => Length::ZERO,
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        self.size = ctx.compute_size(&mut self.child, SizeDef::MAX, LayoutSize::NONE);
        ctx.run_layout(&mut self.child, self.size);
        ctx.place_child(&mut self.child, Point::ZERO);
        ctx.set_clip_path(size.to_rect());
    }

    fn compose(&mut self, ctx: &mut ComposeCtx<'_>) {
        let Some(At { point, with }) = self.at else {
            return;
        };
        let [x, y] = with;
        let own = Point::new(self.size.width * x, self.size.height * y);
        let from = ctx.to_window(Point::ZERO) + own.to_vec2();
        ctx.set_animated_child_scroll_translation(&mut self.child, point - from);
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

/// View of [`over`] and [`room_of`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct Over<V, State> {
    child: V,
    at: Option<At>,
    phantom: PhantomData<fn() -> State>,
}

/// `child` `at` a place of the window, in a space that is as large as it can be: nothing of it is
/// seen beyond that, and the pointer reaches what is under that beside it.
pub fn over<State: 'static, V: WidgetView<State>>(child: V, at: At) -> Over<V, State> {
    Over {
        child,
        at: Some(at),
        phantom: PhantomData,
    }
}

/// As much room as `child` needs, which should draw nothing: the pointer reaches what is under it.
pub fn room_of<State: 'static, V: WidgetView<State>>(child: V) -> Over<V, State> {
    Over {
        child,
        at: None,
        phantom: PhantomData,
    }
}

/// The child, in the path of a message to it.
const CHILD: ViewId = ViewId::new(0);

impl<V, State: 'static> ViewMarker for Over<V, State> {}

impl<V: WidgetView<State>, State: 'static> View<State, (), ViewCtx> for Over<V, State> {
    type Element = Pod<OverWidget>;
    type ViewState = V::ViewState;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let (child, state) = ctx.with_id(CHILD, |ctx| self.child.build(ctx, app_state));
        let child: NewWidget<V::Widget> = child.new_widget;
        let widget = OverWidget {
            child: child.erased().to_pod(),
            at: self.at,
            size: Size::ZERO,
        };
        (ctx.create_pod(widget), state)
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        if self.at != prev.at {
            element.widget.at = self.at;
            element.ctx.request_compose();
        }
        let mut child = OverWidget::child_mut(&mut element);
        ctx.with_id(CHILD, |ctx| {
            let child = child.downcast::<V::Widget>();
            self.child
                .rebuild(&prev.child, view_state, ctx, child, app_state);
        });
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        let mut child = OverWidget::child_mut(&mut element);
        ctx.with_id(CHILD, |ctx| {
            self.child.teardown(view_state, ctx, child.downcast());
        });
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<()> {
        if message.take_first().is_none() {
            return MessageResult::Stale;
        }
        let mut child = OverWidget::child_mut(&mut element);
        self.child
            .message(view_state, message, child.downcast(), app_state)
    }
}
