//! Moving the keyboard focus from the app: Xilem has no view for it.
//!
//! [`focus_on`] wraps a text box and asks for the focus each time its request number
//! changes. Only a widget handling an event or an action may move the focus in Masonry, so
//! it asks with an action, which [`focus_scope`], once around the whole window, carries out.

use std::marker::PhantomData;

use xilem::{
    Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, View, ViewMarker},
    masonry::{
        accesskit::{Node, Role},
        core::{
            AccessCtx, ActionCtx, ChildrenIds, ErasedAction, LayoutCtx, MeasureCtx, NewWidget,
            PaintCtx, PropertiesMut, PropertiesRef, RegisterCtx, Update, UpdateCtx, Widget,
            WidgetId, WidgetMut, WidgetPod,
        },
        imaging::Painter,
        kurbo::{Axis, Point, Size},
        layout::{LayoutSize, LenReq, Length, SizeDef},
        widgets::TextInput,
    },
};

/// The widget that should have the focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusRequest(WidgetId);

/// Either end: asks for the focus, or moves it.
pub struct FocusWidget {
    child: WidgetPod<dyn Widget>,
    /// What to focus once it is in the window.
    asks: Option<WidgetId>,
}

impl FocusWidget {
    fn new(child: NewWidget<impl Widget + ?Sized>, asks: Option<WidgetId>) -> Self {
        Self {
            child: child.erased().to_pod(),
            asks,
        }
    }

    fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.child)
    }
}

impl Widget for FocusWidget {
    type Action = FocusRequest;

    fn on_action(
        &mut self,
        ctx: &mut ActionCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        action: &ErasedAction,
        _source: WidgetId,
    ) {
        if let Some(FocusRequest(target)) = action.downcast_ref::<FocusRequest>() {
            ctx.set_focus(*target);
            ctx.set_handled();
        }
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if let (Update::WidgetAdded, Some(target)) = (event, self.asks.take()) {
            ctx.submit_action::<FocusRequest>(FocusRequest(target));
        }
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.child);
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        ctx.compute_length(
            &mut self.child,
            len_req.into(),
            LayoutSize::maybe(axis.cross(), cross_length),
            axis,
            cross_length,
        )
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let child_size = ctx.compute_size(&mut self.child, SizeDef::fixed(size), size.into());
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

/// View of [`focus_scope`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct FocusScope<V, State, Action> {
    child: V,
    phantom: PhantomData<fn() -> (State, Action)>,
}

/// Carries out the focus requests of the [`focus_on`]s inside `child`.
pub fn focus_scope<V, State, Action>(child: V) -> FocusScope<V, State, Action>
where
    V: WidgetView<State, Action>,
    State: 'static,
    Action: 'static,
{
    FocusScope {
        child,
        phantom: PhantomData,
    }
}

impl<V, State: 'static, Action> ViewMarker for FocusScope<V, State, Action> {}

impl<Child, State, Action> View<State, Action, ViewCtx> for FocusScope<Child, State, Action>
where
    Child: WidgetView<State, Action>,
    State: 'static,
    Action: 'static,
{
    type Element = Pod<FocusWidget>;
    type ViewState = Child::ViewState;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let (child, state) = self.child.build(ctx, app_state);
        let pod = ctx.create_pod(FocusWidget::new(child.new_widget, None));
        (pod, state)
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        let mut child = FocusWidget::child_mut(&mut element);
        self.child
            .rebuild(&prev.child, view_state, ctx, child.downcast(), app_state);
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        let mut child = FocusWidget::child_mut(&mut element);
        self.child.teardown(view_state, ctx, child.downcast());
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        let mut child = FocusWidget::child_mut(&mut element);
        self.child
            .message(view_state, message, child.downcast(), app_state)
    }
}

/// View of [`focus_on`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct FocusOn<V, State, Action> {
    request: u64,
    child: V,
    phantom: PhantomData<fn() -> (State, Action)>,
}

/// Gives the text box `child` the focus each time `request` changes to a new number other
/// than 0, and at once when it is built with one.
pub fn focus_on<V, State, Action>(request: u64, child: V) -> FocusOn<V, State, Action>
where
    V: WidgetView<State, Action, Widget = TextInput>,
    State: 'static,
    Action: 'static,
{
    FocusOn {
        request,
        child,
        phantom: PhantomData,
    }
}

/// The part of `input` that takes the focus: its text area, its only child.
fn text_area(input: &TextInput) -> Option<WidgetId> {
    input.children_ids().first().copied()
}

impl<V, State: 'static, Action> ViewMarker for FocusOn<V, State, Action> {}

impl<Child, State, Action> View<State, Action, ViewCtx> for FocusOn<Child, State, Action>
where
    Child: WidgetView<State, Action, Widget = TextInput>,
    State: 'static,
    Action: 'static,
{
    type Element = Pod<FocusWidget>;
    type ViewState = Child::ViewState;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let (child, state) = self.child.build(ctx, app_state);
        let asks = (self.request != 0)
            .then(|| text_area(&child.new_widget.widget))
            .flatten();
        let pod = ctx.create_pod(FocusWidget::new(child.new_widget, asks));
        (pod, state)
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        let target = {
            let mut child = FocusWidget::child_mut(&mut element);
            let mut input = child.downcast::<TextInput>();
            self.child.rebuild(
                &prev.child,
                view_state,
                ctx,
                input.reborrow_mut(),
                app_state,
            );
            text_area(input.widget)
        };
        if let Some(target) = target
            && self.request != 0
            && self.request != prev.request
        {
            element
                .ctx
                .submit_action::<FocusRequest>(FocusRequest(target));
        }
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        let mut child = FocusWidget::child_mut(&mut element);
        self.child.teardown(view_state, ctx, child.downcast());
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        let mut child = FocusWidget::child_mut(&mut element);
        self.child
            .message(view_state, message, child.downcast(), app_state)
    }
}
