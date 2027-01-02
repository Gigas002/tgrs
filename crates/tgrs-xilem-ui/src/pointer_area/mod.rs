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
            AccessCtx, ActionCtx, ChildrenIds, ComposeCtx, ErasedAction, EventCtx, LayoutCtx,
            MeasureCtx, NewWidget, PaintCtx, PointerButton, PointerEvent, PropertiesMut,
            PropertiesRef, RegisterCtx, Update, UpdateCtx, Widget, WidgetId, WidgetMut, WidgetPod,
        },
        imaging::Painter,
        kurbo::{Axis, Point, Rect, Size},
        layout::{LayoutSize, LenReq, Length},
        widgets::ButtonPress,
    },
};

/// Something the mouse did on the area.
#[derive(Debug, Clone, Copy, PartialEq)]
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
    /// The right button went down, at this point in the window.
    Menu(Rect),
    /// The button that is the area was pressed, which is at this place in the window: only told
    /// [with](PointerArea::with_button) it.
    Button(Rect),
    /// The pointer came over it, or left it: only told [with](PointerArea::with_hover) it.
    Hover(bool),
    /// Where it is in the window: only told [with](PointerArea::with_place) it.
    At(Rect),
}

/// When an area tells where it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Tells {
    Never,
    /// As the pointer comes over it, and when it has moved under that.
    UnderPointer,
    /// When it has moved.
    Always,
}

/// Widget of [`pointer_area`] and [`keep_clicks`]: as large as its child.
pub struct PointerAreaWidget {
    child: WidgetPod<dyn Widget>,
    /// Report what happens; or else keep the left button's presses.
    reports: bool,
    /// Report when the pointer comes and goes too.
    hovers: bool,
    /// Report that the button inside was pressed instead of its own view.
    is_button: bool,
    /// Report where it is then.
    tells: Tells,
    /// The last place it was reported to be at.
    told: Option<Rect>,
    /// The current drag was reported.
    dragged: bool,
}

impl PointerAreaWidget {
    fn new(child: NewWidget<impl Widget + ?Sized>, reports: bool) -> Self {
        Self {
            child: child.erased().to_pod(),
            reports,
            hovers: false,
            is_button: false,
            tells: Tells::Never,
            told: None,
            dragged: false,
        }
    }

    fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.child)
    }
}

/// Where the widget of a context is in the window.
macro_rules! place_of {
    ($ctx:ident) => {{
        let own = $ctx.border_box();
        Rect::from_origin_size($ctx.to_window(own.origin()), own.size())
    }};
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
        if let Update::ChildHoveredChanged(over) = event {
            if *over && self.tells != Tells::Never {
                let place = place_of!(ctx);
                self.told = Some(place);
                ctx.submit_action::<AreaEvent>(AreaEvent::At(place));
            }
            if self.hovers {
                ctx.submit_action::<AreaEvent>(AreaEvent::Hover(*over));
            }
        }
    }

    fn on_anim_frame(
        &mut self,
        ctx: &mut UpdateCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        _interval: u64,
    ) {
        // Nothing tells it that it was moved
        if self.tells == Tells::Always {
            ctx.request_compose();
            ctx.request_anim_frame();
        }
    }

    fn compose(&mut self, ctx: &mut ComposeCtx<'_>) {
        let tells = match self.tells {
            Tells::Never => false,
            Tells::UnderPointer => ctx.has_hovered(),
            Tells::Always => true,
        };
        let place = place_of!(ctx);
        if tells && self.told != Some(place) {
            self.told = Some(place);
            ctx.submit_action::<AreaEvent>(AreaEvent::At(place));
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
                let at = ctx.local_position(event.state.position);
                AreaEvent::Menu(Rect::from_origin_size(ctx.to_window(at), Size::ZERO))
            }
            PointerEvent::Move(event) if event.current.buttons.contains(PointerButton::Primary) => {
                if std::mem::replace(&mut self.dragged, true) {
                    return;
                }
                AreaEvent::Drag
            }
            PointerEvent::Up(event) if primary(event.button) => AreaEvent::Release,
            PointerEvent::Scroll(_) => {
                // What is around it will move it
                if self.tells != Tells::Never {
                    ctx.request_compose();
                }
                return;
            }
            _ => return,
        };
        if self.reports {
            ctx.submit_action::<AreaEvent>(event);
        }
    }

    fn on_action(
        &mut self,
        ctx: &mut ActionCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        action: &ErasedAction,
        _source: WidgetId,
    ) {
        let Some(ButtonPress { button }) = action.downcast_ref().filter(|_| self.is_button) else {
            return;
        };
        ctx.set_handled();
        if button.is_none_or(|button| button == PointerButton::Primary) {
            ctx.submit_action::<AreaEvent>(AreaEvent::Button(place_of!(ctx)));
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
        // Also where it is made larger than the child would be
        ctx.run_layout(&mut self.child, size);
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
    is_button: bool,
    tells: Tells,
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

    /// The child is a button: also tells when and where it is pressed, however that is done.
    /// Its own view isn't told.
    pub fn with_button(self) -> Self {
        Self {
            is_button: true,
            ..self
        }
    }

    /// Also tells where it is, before it tells that the pointer came, and again when it has moved
    /// under that; if `always`, wherever the pointer is.
    pub fn with_place(self, always: bool) -> Self {
        let tells = if always {
            Tells::Always
        } else {
            Tells::UnderPointer
        };
        Self { tells, ..self }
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
        is_button: false,
        tells: Tells::Never,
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
        is_button: false,
        tells: Tells::Never,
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
        (widget.hovers, widget.is_button) = (self.hovers, self.is_button);
        widget.tells = self.tells;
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
        element.widget.tells = self.tells;
        if self.tells != Tells::Never {
            // It may have moved with what is around it
            element.ctx.request_compose();
        }
        if self.tells == Tells::Always {
            element.ctx.request_anim_frame();
        }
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
        drop(child);
        ctx.teardown_action_source(element);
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
