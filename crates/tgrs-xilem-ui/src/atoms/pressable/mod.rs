//! Something to press which looks as its content says, or as a quote. Masonry's buttons
//! center what is in them, and have no bar at their left.

use std::{any::TypeId, marker::PhantomData};

use xilem::{
    Color, Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker},
    masonry::{
        accesskit::{self, Node, Role},
        core::{
            AccessCtx, AccessEvent, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, MeasureCtx,
            PaintCtx, PointerButton, PointerEvent, PropertiesMut, PropertiesRef, QueryCtx,
            RegisterCtx, Update, UpdateCtx, Widget, WidgetMut, WidgetPod,
        },
        imaging::Painter,
        kurbo::{Axis, Point, Size},
        layout::{LayoutSize, LenReq, Length, SizeDef},
    },
};

use super::ripple::{Ripple, Waves};

/// The bar at the left of a [`Fill`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bar {
    /// How wide it is.
    pub width: f64,
    /// Its color.
    pub color: Color,
    /// It is a part of what is behind, as round as that at its left.
    pub is_edge: bool,
}

/// What is behind something to press.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fill {
    /// Its color, and that while the pointer is over it.
    pub colors: [Color; 2],
    /// How round its corners are, clockwise from the top left one.
    pub corners: [f64; 4],
    /// The bar at its left.
    pub bar: Option<Bar>,
    /// What a press makes in it.
    pub ripple: Ripple,
}

impl Fill {
    /// Nothing.
    pub const NONE: Self = Self {
        colors: [Color::TRANSPARENT; 2],
        corners: [0.0; 4],
        bar: None,
        ripple: Ripple::NONE,
    };
}

/// It was pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pressed;

/// Widget of [`pressable`]: as large as what is in it.
pub struct PressableWidget {
    child: WidgetPod<dyn Widget>,
    fill: Fill,
    /// A press does something.
    works: bool,
    waves: Waves,
}

impl PressableWidget {
    fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.child)
    }
}

impl Widget for PressableWidget {
    type Action = Pressed;

    fn accepts_pointer_interaction(&self) -> bool {
        self.works
    }

    fn propagates_pointer_interaction(&self) -> bool {
        false
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.child);
    }

    fn property_changed(&mut self, _ctx: &mut UpdateCtx<'_>, _property_type: TypeId) {}

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::HoveredChanged(_) => ctx.request_paint_only(),
            Update::ActiveChanged(false) => {
                self.waves.release();
                ctx.request_anim_frame();
            }
            _ => {}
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
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        let primary = |button: Option<PointerButton>| {
            button.is_none_or(|button| button == PointerButton::Primary)
        };
        match event {
            PointerEvent::Down(event) if primary(event.button) => {
                ctx.capture_pointer();
                // Not a press on what it is in too
                ctx.set_handled();
                if self.fill.ripple != Ripple::NONE {
                    self.waves.press(ctx.local_position(event.state.position));
                    ctx.request_anim_frame();
                }
            }
            PointerEvent::Up(event) if primary(event.button) && ctx.is_active() => {
                ctx.set_handled();
                if ctx.is_hovered() {
                    ctx.submit_action::<Pressed>(Pressed);
                }
            }
            _ => {}
        }
    }

    fn on_access_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &AccessEvent,
    ) {
        if self.works && event.action == accesskit::Action::Click {
            ctx.submit_action::<Pressed>(Pressed);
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
        let child_size = ctx.compute_size(&mut self.child, SizeDef::fixed(size), size.into());
        ctx.run_layout(&mut self.child, child_size);
        ctx.place_child(&mut self.child, Point::ZERO);
        ctx.derive_baselines(&self.child);
        ctx.set_paint_insets(self.fill.ripple.beyond(size));
    }

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let [usual, hovered] = self.fill.colors;
        let color = if ctx.is_hovered() { hovered } else { usual };
        let whole = ctx.border_box();
        let [top_left, top_right, bottom_right, bottom_left] = self.fill.corners;
        let shape = whole.to_rounded_rect((top_left, top_right, bottom_right, bottom_left));
        painter.fill(shape, color).draw();
        let Fill {
            ripple, corners, ..
        } = &self.fill;
        self.waves.draw(ripple, whole, *corners, painter);
        let Some(bar) = self.fill.bar else {
            return;
        };
        let left = whole.with_size(Size::new(bar.width, whole.height()));
        if bar.is_edge {
            painter.push_fill_clip(left);
            painter.fill(shape, bar.color).draw();
            painter.pop_clip();
        } else {
            painter.fill(left.to_rounded_rect(1.0), bar.color).draw();
        }
    }

    fn get_cursor(&self, _ctx: &QueryCtx<'_>, _pos: Point) -> CursorIcon {
        CursorIcon::Pointer
    }

    fn accessibility_role(&self) -> Role {
        if self.works {
            Role::Button
        } else {
            Role::GenericContainer
        }
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        if self.works {
            node.add_action(accesskit::Action::Click);
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::from_slice(&[self.child.id()])
    }
}

/// View of [`pressable`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct Pressable<V, F, State> {
    child: V,
    fill: Fill,
    on_press: Option<F>,
    phantom: PhantomData<fn() -> State>,
}

/// `child` with `fill` behind it; a press on it does `on_press`, if there is that.
pub fn pressable<V, F, State>(child: V, fill: Fill, on_press: Option<F>) -> Pressable<V, F, State>
where
    State: 'static,
    V: WidgetView<State>,
    F: Fn(&mut State) + Send + Sync + 'static,
{
    Pressable {
        child,
        fill,
        on_press,
        phantom: PhantomData,
    }
}

/// The child, in the path of a message to it.
const CHILD: ViewId = ViewId::new(0);

impl<V, F, State: 'static> ViewMarker for Pressable<V, F, State> {}

impl<Child, F, State> View<State, (), ViewCtx> for Pressable<Child, F, State>
where
    Child: WidgetView<State>,
    F: Fn(&mut State) + Send + Sync + 'static,
    State: 'static,
{
    type Element = Pod<PressableWidget>;
    type ViewState = Child::ViewState;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let (child, state) = ctx.with_id(CHILD, |ctx| self.child.build(ctx, app_state));
        let widget = PressableWidget {
            child: child.new_widget.erased().to_pod(),
            fill: self.fill,
            works: self.on_press.is_some(),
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
        if self.fill != prev.fill {
            element.widget.fill = self.fill;
            // The wave of another look may go farther
            element.ctx.request_layout();
            element.ctx.request_render();
        }
        if self.on_press.is_some() != prev.on_press.is_some() {
            element.widget.works = self.on_press.is_some();
            element.ctx.request_accessibility_update();
        }
        let mut child = PressableWidget::child_mut(&mut element);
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
        let mut child = PressableWidget::child_mut(&mut element);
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
            return match (message.take_message::<Pressed>(), &self.on_press) {
                (Some(_), Some(on_press)) => {
                    on_press(app_state);
                    MessageResult::Action(())
                }
                _ => MessageResult::Stale,
            };
        }
        let mut child = PressableWidget::child_mut(&mut element);
        self.child
            .message(view_state, message, child.downcast(), app_state)
    }
}
