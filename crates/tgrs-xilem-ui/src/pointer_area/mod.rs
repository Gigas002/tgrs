//! What the mouse does on a whole area, a message's row for example: [`pointer_area`]
//! reports it, and [`keep_clicks`] around a button inside keeps that button's clicks from
//! it.

use std::{any::TypeId, marker::PhantomData};

use xilem::{
    Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker},
    masonry::{
        accesskit::{Node, Role},
        core::{
            AccessCtx, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, NewWidget, PaintCtx,
            PointerButton, PointerEvent, PropertiesMut, PropertiesRef, RegisterCtx, Update,
            UpdateCtx, Widget, WidgetMut, WidgetPod,
        },
        imaging::Painter,
        kurbo::{Axis, Point, Size},
        layout::{LayoutSize, LenReq, Length, SizeDef},
    },
};

/// Something the mouse did on the area.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AreaEvent {
    /// The left button went down, for the `clicks`th time, with or without `Ctrl`.
    Press {
        /// 2 for a double click.
        clicks: usize,
        /// `Ctrl` is held.
        ctrl: bool,
    },
    /// The pointer came here with the left button down.
    Drag,
    /// The left button went up.
    Release,
    /// The right button went down.
    Menu,
    /// The pointer came over it, or left it: only told [with](PointerArea::with_hover) it.
    Hover(bool),
}

/// Widget of [`pointer_area`] and [`keep_clicks`]: as large as its child.
pub struct PointerAreaWidget {
    child: WidgetPod<dyn Widget>,
    /// Report what happens; or else keep the left button's presses.
    reports: bool,
    /// Report when the pointer comes and goes too.
    hovers: bool,
    /// The current drag was reported.
    dragged: bool,
}

impl PointerAreaWidget {
    fn new(child: NewWidget<impl Widget + ?Sized>, reports: bool) -> Self {
        Self {
            child: child.erased().to_pod(),
            reports,
            hovers: false,
            dragged: false,
        }
    }

    fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.child)
    }
}

impl Widget for PointerAreaWidget {
    type Action = AreaEvent;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.child);
    }

    fn property_changed(&mut self, _ctx: &mut UpdateCtx<'_>, _property_type: TypeId) {}

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if let Update::HoveredChanged(false) | Update::ChildHoveredChanged(false) = event {
            self.dragged = false;
        }
        if let Update::ChildHoveredChanged(over) = event
            && self.hovers
        {
            ctx.submit_action::<AreaEvent>(AreaEvent::Hover(*over));
        }
    }

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        let primary = |button: Option<PointerButton>| {
            button.is_none_or(|button| button == PointerButton::Primary)
        };
        let event = match event {
            PointerEvent::Down(event) if primary(event.button) => {
                if !self.reports {
                    ctx.set_handled();
                    return;
                }
                AreaEvent::Press {
                    clicks: usize::from(event.state.count),
                    ctrl: event.state.modifiers.ctrl(),
                }
            }
            PointerEvent::Down(event) if event.button == Some(PointerButton::Secondary) => {
                AreaEvent::Menu
            }
            PointerEvent::Move(event) if event.current.buttons.contains(PointerButton::Primary) => {
                if std::mem::replace(&mut self.dragged, true) {
                    return;
                }
                AreaEvent::Drag
            }
            PointerEvent::Up(event) if primary(event.button) => AreaEvent::Release,
            _ => return,
        };
        if self.reports {
            ctx.submit_action::<AreaEvent>(event);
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
        let context = LayoutSize::maybe(axis.cross(), cross_length);
        ctx.compute_length(&mut self.child, len_req.into(), context, axis, cross_length)
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let child_size = ctx.compute_size(&mut self.child, SizeDef::fit(size), size.into());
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

/// View of [`pointer_area`] and [`keep_clicks`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct PointerArea<V, F, State, Action> {
    child: V,
    on_event: Option<F>,
    hovers: bool,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<V, F, State, Action> PointerArea<V, F, State, Action> {
    /// Also tells when the pointer comes and goes, after which the views are built again.
    pub fn with_hover(self) -> Self {
        Self {
            hovers: true,
            ..self
        }
    }
}

/// Calls `on_event` with what the mouse does on `child`.
pub fn pointer_area<V, F, State, Action>(child: V, on_event: F) -> PointerArea<V, F, State, Action>
where
    State: 'static,
    Action: 'static,
    V: WidgetView<State, Action>,
    F: Fn(&mut State, AreaEvent) -> Action + Send + Sync + 'static,
{
    PointerArea {
        child,
        on_event: Some(on_event),
        hovers: false,
        phantom: PhantomData,
    }
}

/// The type of the listener [`keep_clicks`] hasn't got.
type Unheard<State, Action> = fn(&mut State, AreaEvent) -> Action;

/// Keeps the clicks on `child` from the [`pointer_area`] around it.
pub fn keep_clicks<V, State, Action>(
    child: V,
) -> PointerArea<V, Unheard<State, Action>, State, Action>
where
    State: 'static,
    Action: 'static,
    V: WidgetView<State, Action>,
{
    PointerArea {
        child,
        on_event: None,
        hovers: false,
        phantom: PhantomData,
    }
}

/// The child, in the path of a message to it.
const CHILD: ViewId = ViewId::new(0);

impl<V, F, State: 'static, Action> ViewMarker for PointerArea<V, F, State, Action> {}

impl<Child, F, State, Action> View<State, Action, ViewCtx> for PointerArea<Child, F, State, Action>
where
    Child: WidgetView<State, Action>,
    F: Fn(&mut State, AreaEvent) -> Action + Send + Sync + 'static,
    State: 'static,
    Action: 'static,
{
    type Element = Pod<PointerAreaWidget>;
    type ViewState = Child::ViewState;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let (child, state) = ctx.with_id(CHILD, |ctx| self.child.build(ctx, app_state));
        let mut widget = PointerAreaWidget::new(child.new_widget, self.on_event.is_some());
        widget.hovers = self.hovers;
        let pod = ctx.with_action_widget(|ctx| ctx.create_pod(widget));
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
        let mut child = PointerAreaWidget::child_mut(&mut element);
        ctx.with_id(CHILD, |ctx| {
            let child = child.downcast::<Child::Widget>();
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
        let mut child = PointerAreaWidget::child_mut(&mut element);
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
    ) -> MessageResult<Action> {
        if message.take_first().is_none() {
            return match (message.take_message::<AreaEvent>(), &self.on_event) {
                (Some(event), Some(on_event)) => MessageResult::Action(on_event(app_state, *event)),
                _ => MessageResult::Stale,
            };
        }
        let mut child = PointerAreaWidget::child_mut(&mut element);
        self.child
            .message(view_state, message, child.downcast(), app_state)
    }
}
