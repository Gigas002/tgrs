//! Masonry's button, which looks as its properties say, with the wave a press makes.

use std::{any::TypeId, marker::PhantomData};

use xilem::{
    Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker},
    masonry::{
        accesskit::{self, Node, Role},
        core::{
            AccessCtx, AccessEvent, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, PaintCtx,
            PointerButton, PointerEvent, PropertiesMut, PropertiesRef, RegisterCtx, TextEvent,
            Update, UpdateCtx, UsesProperty, Widget, WidgetMut, WidgetPod,
            keyboard::{Key, NamedKey},
        },
        imaging::Painter,
        kurbo::{Axis, Size},
        layout::{LayoutSize, LenReq, Length, SizeDef},
        properties::{BorderWidth, CornerRadius},
        theme::BASIC_WIDGET_HEIGHT,
        widgets::ButtonPress,
    },
};

use super::ripple::{Ripple, Waves};

/// Widget of [`button`], with what is in it in the middle.
pub struct PushButton {
    child: WidgetPod<dyn Widget>,
    waves: Waves,
}

impl PushButton {
    fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.child)
    }
}

impl UsesProperty<Ripple> for PushButton {}

/// A press of `button` does what the button does.
fn is_primary(button: Option<PointerButton>) -> bool {
    button.is_none_or(|button| button == PointerButton::Primary)
}

impl Widget for PushButton {
    type Action = ButtonPress;

    fn accepts_focus(&self) -> bool {
        true
    }

    fn propagates_pointer_interaction(&self) -> bool {
        false
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.child);
    }

    fn property_changed(&mut self, ctx: &mut UpdateCtx<'_>, property_type: TypeId) {
        if property_type == TypeId::of::<Ripple>() {
            // That of another look may go farther
            ctx.request_layout();
        }
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if let Update::ActiveChanged(false) = event {
            self.waves.release();
            ctx.request_anim_frame();
        }
    }

    fn on_anim_frame(
        &mut self,
        ctx: &mut UpdateCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        interval: u64,
    ) {
        if self.waves.pass(interval as f64 * 1e-9) {
            ctx.request_anim_frame();
        }
        ctx.request_paint_only();
    }

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        match event {
            PointerEvent::Down(event) => {
                ctx.request_focus();
                ctx.capture_pointer();
                let ripple = props.get::<Ripple>(ctx.property_cache());
                if is_primary(event.button) && *ripple != Ripple::NONE {
                    self.waves.press(ctx.local_position(event.state.position));
                    ctx.request_anim_frame();
                }
            }
            PointerEvent::Up(event) if ctx.is_active() && ctx.is_hovered() => {
                let button = event.button;
                ctx.submit_action::<ButtonPress>(ButtonPress { button });
            }
            _ => {}
        }
    }

    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        if let TextEvent::Keyboard(event) = event
            && event.state.is_up()
            && (event.key == Key::Character(" ".into()) || event.key == Key::Named(NamedKey::Enter))
        {
            ctx.submit_action::<ButtonPress>(ButtonPress { button: None });
        }
    }

    fn on_access_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &AccessEvent,
    ) {
        if event.action == accesskit::Action::Click {
            ctx.submit_action::<ButtonPress>(ButtonPress { button: None });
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
        let child = &mut self.child;
        let length = ctx.compute_length(child, len_req.into(), context, axis, cross_length);
        match axis {
            Axis::Horizontal => length,
            // As high as a text box beside it, as Masonry has it
            Axis::Vertical => length.max(BASIC_WIDGET_HEIGHT),
        }
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, props: &PropertiesRef<'_>, size: Size) {
        let child = ctx.compute_size(&mut self.child, SizeDef::fit(size), size.into());
        ctx.run_layout(&mut self.child, child);
        let corner = (size - child).to_vec2() / 2.0;
        ctx.place_child(&mut self.child, corner.to_point());
        ctx.derive_baselines(&self.child);
        let ripple = props.get::<Ripple>(ctx.property_cache());
        ctx.set_paint_insets(ripple.beyond(size));
    }

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let whole = ctx.border_box();
        let cache = ctx.property_cache();
        let ripple = props.get::<Ripple>(cache);
        let line = props.get::<BorderWidth>(cache).width.get();
        let radius = props.get::<CornerRadius>(cache).radius.get();
        // As round as the button is where the line around it ends
        let corners = [(radius - line).max(0.0); 4];
        self.waves
            .draw(ripple, whole.inset(-line), corners, painter);
    }

    fn accessibility_role(&self) -> Role {
        Role::Button
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        node.add_action(accesskit::Action::Click);
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.child.id()])
    }
}

/// View of [`button`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct Button<V, F, State> {
    child: V,
    on_press: F,
    phantom: PhantomData<fn() -> State>,
}

/// A button with `child` in it. A press on it does `on_press`, and so do the keys of a button
/// that has the focus.
pub fn button<V, F, State>(child: V, on_press: F) -> Button<V, F, State>
where
    State: 'static,
    V: WidgetView<State>,
    F: Fn(&mut State) + Send + Sync + 'static,
{
    Button {
        child,
        on_press,
        phantom: PhantomData,
    }
}

/// The child, in the path of a message to it.
const CHILD: ViewId = ViewId::new(0);

impl<V, F, State: 'static> ViewMarker for Button<V, F, State> {}

impl<Child, F, State> View<State, (), ViewCtx> for Button<Child, F, State>
where
    Child: WidgetView<State>,
    F: Fn(&mut State) + Send + Sync + 'static,
    State: 'static,
{
    type Element = Pod<PushButton>;
    type ViewState = Child::ViewState;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let (child, state) = ctx.with_id(CHILD, |ctx| self.child.build(ctx, app_state));
        let widget = PushButton {
            child: child.new_widget.erased().to_pod(),
            waves: Waves::default(),
        };
        (ctx.with_action_widget(|ctx| ctx.create_pod(widget)), state)
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        let mut child = PushButton::child_mut(&mut element);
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
        let mut child = PushButton::child_mut(&mut element);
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
    ) -> MessageResult<()> {
        if message.take_first().is_none() {
            return match message.take_message::<ButtonPress>() {
                Some(press) if is_primary(press.button) => {
                    (self.on_press)(app_state);
                    MessageResult::Action(())
                }
                Some(_) => MessageResult::Nop,
                None => MessageResult::Stale,
            };
        }
        let mut child = PushButton::child_mut(&mut element);
        self.child
            .message(view_state, message, child.downcast(), app_state)
    }
}
