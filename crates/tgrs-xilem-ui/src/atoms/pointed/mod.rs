//! Something that is drawn on a button, and otherwise while the pointer is over that: the
//! properties of Masonry only tell a widget of the pointer over itself.

use std::{any::TypeId, marker::PhantomData};

use xilem::{
    Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker},
    masonry::{
        accesskit::{Node, Role},
        core::{
            AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NewWidget, NoAction, PaintCtx,
            PropertiesMut, PropertiesRef, QueryCtx, RegisterCtx, Update, UpdateCtx, Widget,
            WidgetMut, WidgetPod, WidgetRef,
        },
        imaging::Painter,
        kurbo::{Axis, Point, Size},
        layout::{LayoutSize, LenReq, Length, SizeDef},
    },
};

/// Widget of [`pointed`]: as large as the button.
pub struct PointedWidget {
    button: WidgetPod<dyn Widget>,
    /// What is on it, and what is while the pointer is over it.
    on_it: [WidgetPod<dyn Widget>; 2],
    pointed: bool,
}

impl PointedWidget {
    fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>, at: usize) -> WidgetMut<'t, dyn Widget> {
        let widget = &mut this.widget;
        let child = match at.checked_sub(1) {
            None => &mut widget.button,
            Some(at) => &mut widget.on_it[at],
        };
        this.ctx.get_mut(child)
    }
}

impl Widget for PointedWidget {
    type Action = NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.button);
        for child in &mut self.on_it {
            ctx.register_child(child);
        }
    }

    fn property_changed(&mut self, _ctx: &mut UpdateCtx<'_>, _property_type: TypeId) {}

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::WidgetAdded => {}
            Update::ChildHoveredChanged(over) => self.pointed = *over,
            _ => return,
        }
        let [usual, pointed] = &mut self.on_it;
        ctx.set_stashed(usual, self.pointed);
        ctx.set_stashed(pointed, !self.pointed);
        ctx.request_layout();
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        let context = LayoutSize::maybe(axis.cross(), cross_length);
        ctx.compute_length(
            &mut self.button,
            len_req.into(),
            context,
            axis,
            cross_length,
        )
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let button = ctx.compute_size(&mut self.button, SizeDef::fit(size), size.into());
        ctx.run_layout(&mut self.button, button);
        ctx.place_child(&mut self.button, Point::ZERO);
        let seen = &mut self.on_it[usize::from(self.pointed)];
        let own = ctx.compute_size(seen, SizeDef::fit(size), size.into());
        ctx.run_layout(seen, own);
        let corner = (size.to_vec2() - own.to_vec2()) / 2.0;
        ctx.place_child(seen, corner.to_point());
        ctx.derive_baselines(&self.button);
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        _painter: &mut Painter<'_>,
    ) {
    }

    fn find_widget_under_pointer<'c>(
        &'c self,
        ctx: QueryCtx<'c>,
        pos: Point,
    ) -> Option<WidgetRef<'c, dyn Widget>> {
        // What is on the button would keep the presses from it
        ctx.get(self.button.id()).find_widget_under_pointer(pos)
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
        let [usual, pointed] = &self.on_it;
        ChildrenIds::from_slice(&[self.button.id(), usual.id(), pointed.id()])
    }
}

/// View of [`pointed`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct Pointed<B, V, State, Action> {
    button: B,
    on_it: [V; 2],
    phantom: PhantomData<fn() -> (State, Action)>,
}

/// `button` with the first of `on_it` in its middle, or the second while the pointer is over it.
/// Neither hears of the mouse.
pub fn pointed<B, V, State, Action>(button: B, on_it: [V; 2]) -> Pointed<B, V, State, Action>
where
    State: 'static,
    Action: 'static,
    B: WidgetView<State, Action>,
    V: WidgetView<State, Action>,
{
    Pointed {
        button,
        on_it,
        phantom: PhantomData,
    }
}

/// The button, in the path of a message to it.
const BUTTON: ViewId = ViewId::new(0);

/// The path to what is on it.
fn on_it(at: usize) -> ViewId {
    ViewId::new(1 + at as u64)
}

impl<B, V, State: 'static, Action> ViewMarker for Pointed<B, V, State, Action> {}

impl<B, V, State, Action> View<State, Action, ViewCtx> for Pointed<B, V, State, Action>
where
    B: WidgetView<State, Action>,
    V: WidgetView<State, Action>,
    State: 'static,
    Action: 'static,
{
    type Element = Pod<PointedWidget>;
    type ViewState = (B::ViewState, [V::ViewState; 2]);

    fn build(&self, ctx: &mut ViewCtx, state: &mut State) -> (Self::Element, Self::ViewState) {
        let (button, button_state) = ctx.with_id(BUTTON, |ctx| self.button.build(ctx, state));
        let mut build = |at: usize| ctx.with_id(on_it(at), |ctx| self.on_it[at].build(ctx, state));
        let ((usual, usual_state), (over, over_state)) = (build(0), build(1));
        let pod = |widget: NewWidget<V::Widget>| widget.erased().to_pod();
        let widget = PointedWidget {
            button: button.new_widget.erased().to_pod(),
            on_it: [pod(usual.new_widget), pod(over.new_widget)],
            pointed: false,
        };
        let pod = ctx.create_pod(widget);
        (pod, (button_state, [usual_state, over_state]))
    }

    fn rebuild(
        &self,
        prev: &Self,
        (button_state, states): &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        state: &mut State,
    ) {
        let mut button = PointedWidget::child_mut(&mut element, 0);
        ctx.with_id(BUTTON, |ctx| {
            let button = button.downcast::<B::Widget>();
            self.button
                .rebuild(&prev.button, button_state, ctx, button, state);
        });
        drop(button);
        for (at, view_state) in states.iter_mut().enumerate() {
            let mut child = PointedWidget::child_mut(&mut element, 1 + at);
            ctx.with_id(on_it(at), |ctx| {
                let child = child.downcast::<V::Widget>();
                self.on_it[at].rebuild(&prev.on_it[at], view_state, ctx, child, state);
            });
        }
    }

    fn teardown(
        &self,
        (button_state, states): &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        let mut button = PointedWidget::child_mut(&mut element, 0);
        ctx.with_id(BUTTON, |ctx| {
            self.button.teardown(button_state, ctx, button.downcast());
        });
        drop(button);
        for (at, view_state) in states.iter_mut().enumerate() {
            let mut child = PointedWidget::child_mut(&mut element, 1 + at);
            ctx.with_id(on_it(at), |ctx| {
                self.on_it[at].teardown(view_state, ctx, child.downcast());
            });
        }
    }

    fn message(
        &self,
        (button_state, _): &mut Self::ViewState,
        message: &mut MessageCtx,
        mut element: Mut<'_, Self::Element>,
        state: &mut State,
    ) -> MessageResult<Action> {
        if message.take_first() != Some(BUTTON) {
            return MessageResult::Stale;
        }
        let mut button = PointedWidget::child_mut(&mut element, 0);
        self.button
            .message(button_state, message, button.downcast(), state)
    }
}
