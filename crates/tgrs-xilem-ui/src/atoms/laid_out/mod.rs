//! What happens once a view has its size: nothing of it is seen beyond that, or it is noted.

use std::{
    any::TypeId,
    marker::PhantomData,
    sync::{Arc, Mutex, PoisonError},
};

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
        layout::{Dim, LayoutSize, LenReq, Length, SizeDef},
    },
    style::Style,
    view::sized_box,
};

/// What happens with a size.
type Then = Arc<dyn Fn(&mut LayoutCtx<'_>, Size) + Send + Sync>;

/// Widget of [`clipped`] and [`measured`].
pub struct LaidOutWidget {
    child: WidgetPod<dyn Widget>,
    then: Then,
}

impl LaidOutWidget {
    fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.child)
    }
}

impl Widget for LaidOutWidget {
    type Action = NoAction;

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
        let context = LayoutSize::maybe(axis.cross(), cross_length);
        ctx.compute_length(&mut self.child, len_req.into(), context, axis, cross_length)
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let child_size = ctx.compute_size(&mut self.child, SizeDef::fit(size), size.into());
        ctx.run_layout(&mut self.child, child_size);
        ctx.place_child(&mut self.child, Point::ZERO);
        ctx.derive_baselines(&self.child);
        (self.then)(ctx, size);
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

struct LaidOut<V, State> {
    child: V,
    then: Then,
    phantom: PhantomData<fn() -> State>,
}

/// `child`, and nothing of what is moved out of its place.
pub fn clipped<State: 'static, V: WidgetView<State>>(
    child: V,
) -> impl WidgetView<State> + use<State, V> {
    LaidOut {
        child,
        then: Arc::new(|ctx: &mut LayoutCtx<'_>, size: Size| ctx.set_clip_path(size.to_rect())),
        phantom: PhantomData,
    }
}

/// How high the rows of a list are that were laid out.
#[derive(Debug, Clone, Default)]
pub struct Heights(Arc<Mutex<Vec<f64>>>);

impl Heights {
    fn note(&self, row: usize, high: f64) {
        let mut rows = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if rows.len() <= row {
            rows.resize(row + 1, 0.0);
        }
        rows[row] = high;
    }

    /// How high the first `count` rows are together.
    pub fn of_first(&self, count: usize) -> f64 {
        let rows = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        rows.iter().take(count).sum()
    }
}

/// The row `row` of a list, as wide as that: its height is noted in `heights`.
pub fn measured<State: 'static, V: WidgetView<State>>(
    child: V,
    row: usize,
    heights: &Heights,
) -> impl WidgetView<State> + use<State, V> {
    let heights = heights.clone();
    let row = LaidOut {
        child,
        then: Arc::new(move |_: &mut LayoutCtx<'_>, size: Size| heights.note(row, size.height)),
        phantom: PhantomData,
    };
    sized_box(row).width(Dim::Stretch)
}

/// The child, in the path of a message to it.
const CHILD: ViewId = ViewId::new(0);

impl<V, State: 'static> ViewMarker for LaidOut<V, State> {}

impl<V: WidgetView<State>, State: 'static> View<State, (), ViewCtx> for LaidOut<V, State> {
    type Element = Pod<LaidOutWidget>;
    type ViewState = V::ViewState;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let (child, state) = ctx.with_id(CHILD, |ctx| self.child.build(ctx, app_state));
        let child: NewWidget<V::Widget> = child.new_widget;
        let child = child.erased().to_pod();
        let then = Arc::clone(&self.then);
        (ctx.create_pod(LaidOutWidget { child, then }), state)
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        element.widget.then = Arc::clone(&self.then);
        let mut child = LaidOutWidget::child_mut(&mut element);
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
        let mut child = LaidOutWidget::child_mut(&mut element);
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
        if message.take_first() != Some(CHILD) {
            return MessageResult::Stale;
        }
        let mut child = LaidOutWidget::child_mut(&mut element);
        self.child
            .message(view_state, message, child.downcast(), app_state)
    }
}
