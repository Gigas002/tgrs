//! Something at a place beside a view, or over its edge, that takes no room.

use std::{any::TypeId, marker::PhantomData};

use xilem::{
    Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker},
    masonry::{
        accesskit::{Node, Role},
        core::{
            AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NewWidget, NoAction, PaintCtx,
            PropertiesRef, RegisterCtx, UpdateCtx, Widget, WidgetMut, WidgetPod,
        },
        imaging::Painter,
        kurbo::{Axis, Point, Size},
        layout::{LayoutSize, LenReq, Length, SizeDef},
    },
};

/// Where something is, from how large the view is and how large that is itself: from the view's
/// upper left corner to its own.
pub type PlaceOf = fn(Size, Size) -> Point;

/// Widget of [`attached`]: as large as the view.
pub struct AttachedWidget {
    /// The view, and what is attached to it.
    children: [WidgetPod<dyn Widget>; 2],
    place: PlaceOf,
}

impl AttachedWidget {
    fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>, at: usize) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.children[at])
    }
}

impl Widget for AttachedWidget {
    type Action = NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        for child in &mut self.children {
            ctx.register_child(child);
        }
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
        let context = LayoutSize::maybe(axis.cross(), cross_length);
        let view = &mut self.children[0];
        ctx.compute_length(view, len_req.into(), context, axis, cross_length)
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let [view, attached] = &mut self.children;
        // Also where it is made larger than it would be
        ctx.run_layout(view, size);
        ctx.place_child(view, Point::ZERO);
        let own = ctx.compute_size(attached, SizeDef::MAX, LayoutSize::NONE);
        ctx.run_layout(attached, own);
        ctx.place_child(attached, (self.place)(size, own));
        ctx.derive_baselines(&self.children[0]);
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
        let ids = self.children.each_ref().map(WidgetPod::id);
        ChildrenIds::from_slice(&ids)
    }
}

/// View of [`attached`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct Attached<V, A, State, Action> {
    view: V,
    attached: A,
    place: PlaceOf,
    phantom: PhantomData<fn() -> (State, Action)>,
}

/// `view` with `other` at this `place`, over what is there.
pub fn attached<V, A, State, Action>(
    view: V,
    other: A,
    place: PlaceOf,
) -> Attached<V, A, State, Action>
where
    State: 'static,
    Action: 'static,
    V: WidgetView<State, Action>,
    A: WidgetView<State, Action>,
{
    Attached {
        view,
        attached: other,
        place,
        phantom: PhantomData,
    }
}

/// The view, in the path of a message to it.
const VIEW: ViewId = ViewId::new(0);
/// What is attached to it.
const OTHER: ViewId = ViewId::new(1);

impl<V, A, State: 'static, Action> ViewMarker for Attached<V, A, State, Action> {}

impl<V, A, State, Action> View<State, Action, ViewCtx> for Attached<V, A, State, Action>
where
    V: WidgetView<State, Action>,
    A: WidgetView<State, Action>,
    State: 'static,
    Action: 'static,
{
    type Element = Pod<AttachedWidget>;
    type ViewState = (V::ViewState, A::ViewState);

    fn build(&self, ctx: &mut ViewCtx, state: &mut State) -> (Self::Element, Self::ViewState) {
        let (view, view_state) = ctx.with_id(VIEW, |ctx| self.view.build(ctx, state));
        let (other, other_state) = ctx.with_id(OTHER, |ctx| self.attached.build(ctx, state));
        let view: NewWidget<V::Widget> = view.new_widget;
        let other: NewWidget<A::Widget> = other.new_widget;
        let widget = AttachedWidget {
            children: [view.erased().to_pod(), other.erased().to_pod()],
            place: self.place,
        };
        (ctx.create_pod(widget), (view_state, other_state))
    }

    fn rebuild(
        &self,
        prev: &Self,
        (view_state, other_state): &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        state: &mut State,
    ) {
        let mut view = AttachedWidget::child_mut(&mut element, 0);
        ctx.with_id(VIEW, |ctx| {
            let view = view.downcast::<V::Widget>();
            self.view.rebuild(&prev.view, view_state, ctx, view, state);
        });
        drop(view);
        let mut other = AttachedWidget::child_mut(&mut element, 1);
        ctx.with_id(OTHER, |ctx| {
            let other = other.downcast::<A::Widget>();
            self.attached
                .rebuild(&prev.attached, other_state, ctx, other, state);
        });
    }

    fn teardown(
        &self,
        (view_state, other_state): &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        let mut view = AttachedWidget::child_mut(&mut element, 0);
        ctx.with_id(VIEW, |ctx| {
            self.view.teardown(view_state, ctx, view.downcast());
        });
        drop(view);
        let mut other = AttachedWidget::child_mut(&mut element, 1);
        ctx.with_id(OTHER, |ctx| {
            self.attached.teardown(other_state, ctx, other.downcast());
        });
    }

    fn message(
        &self,
        (view_state, other_state): &mut Self::ViewState,
        message: &mut MessageCtx,
        mut element: Mut<'_, Self::Element>,
        state: &mut State,
    ) -> MessageResult<Action> {
        match message.take_first() {
            Some(VIEW) => {
                let mut view = AttachedWidget::child_mut(&mut element, 0);
                self.view
                    .message(view_state, message, view.downcast(), state)
            }
            Some(OTHER) => {
                let mut other = AttachedWidget::child_mut(&mut element, 1);
                self.attached
                    .message(other_state, message, other.downcast(), state)
            }
            _ => MessageResult::Stale,
        }
    }
}
