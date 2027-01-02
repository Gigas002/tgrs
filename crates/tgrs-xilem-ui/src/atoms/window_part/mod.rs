//! The parts of a window's frame: what it is moved by, and its buttons. Only a widget can ask
//! for what they do, and not the app.

use std::{any::TypeId, marker::PhantomData};

use xilem::{
    Color, Pod, ViewCtx,
    core::{MessageCtx, MessageResult, Mut, View, ViewMarker},
    masonry::{
        accesskit::{self, Node, Role},
        core::{
            AccessCtx, AccessEvent, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, PaintCtx,
            PointerButton, PointerEvent, PropertiesMut, PropertiesRef, RegisterCtx, Update,
            UpdateCtx, Widget,
        },
        dpi::LogicalPosition,
        imaging::Painter,
        kurbo::{Axis, Size},
        layout::{LenReq, Length},
    },
};

/// A part of the frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// Moves the window; two presses let it fill the screen or not, and the right button opens
    /// its menu.
    Grip,
    /// Puts the window away.
    Minimize,
    /// Lets it fill the screen, or not anymore.
    Maximize,
    /// Closes it.
    Close,
}

/// The window is to be closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Closes;

/// Widget of [`window_part`]: as large as there is space.
pub struct WindowPartWidget {
    part: Part,
    /// Its color, and that under the pointer.
    fills: [Color; 2],
    says: String,
}

impl WindowPartWidget {
    /// A button does what it is for.
    fn press(&self, ctx: &mut EventCtx<'_>) {
        match self.part {
            Part::Grip => {}
            Part::Minimize => ctx.minimize(),
            Part::Maximize => ctx.toggle_maximized(),
            Part::Close => ctx.submit_action::<Closes>(Closes),
        }
    }
}

impl Widget for WindowPartWidget {
    type Action = Closes;

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn property_changed(&mut self, _ctx: &mut UpdateCtx<'_>, _property_type: TypeId) {}

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if let Update::HoveredChanged(_) = event {
            ctx.request_paint_only();
        }
    }

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        let is_grip = self.part == Part::Grip;
        match event {
            PointerEvent::Down(event) if is_grip => {
                ctx.set_handled();
                match event.button {
                    // The desktop has the pointer from then on, so nothing tells of its moves
                    Some(PointerButton::Primary) if event.state.count < 2 => ctx.drag_window(),
                    Some(PointerButton::Primary) => ctx.toggle_maximized(),
                    Some(PointerButton::Secondary) => {
                        let at = ctx.local_position(event.state.position);
                        let at = ctx.to_window(at);
                        ctx.show_window_menu(LogicalPosition::new(at.x, at.y));
                    }
                    _ => {}
                }
            }
            PointerEvent::Down(event) if event.button == Some(PointerButton::Primary) => {
                ctx.set_handled();
                ctx.capture_pointer();
            }
            PointerEvent::Up(event)
                if event.button == Some(PointerButton::Primary) && ctx.is_active() =>
            {
                ctx.set_handled();
                if ctx.is_hovered() {
                    self.press(ctx);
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
        if event.action == accesskit::Action::Click {
            self.press(ctx);
        }
    }

    fn measure(
        &mut self,
        _ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        _axis: Axis,
        _len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        Length::ZERO
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, _size: Size) {}

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let [usual, hovered] = self.fills;
        let fill = if ctx.is_hovered() { hovered } else { usual };
        painter.fill(ctx.content_box(), fill).draw();
    }

    fn accessibility_role(&self) -> Role {
        match self.part {
            Part::Grip => Role::TitleBar,
            _ => Role::Button,
        }
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        if self.part != Part::Grip {
            node.set_label(self.says.as_str());
            node.add_action(accesskit::Action::Click);
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }

    fn get_debug_text(&self) -> Option<String> {
        Some(self.says.clone())
    }
}

/// View of [`window_part`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct WindowPart<F, State> {
    part: Part,
    fills: [Color; 2],
    says: String,
    on_close: F,
    phantom: PhantomData<fn() -> State>,
}

/// This `part` of the frame, which `says` what it is for, in the first of `fills` or in the
/// second under the pointer. That to close the window does `on_close`, and the others what they
/// are for by themselves.
pub fn window_part<F, State>(
    part: Part,
    says: &str,
    fills: [Color; 2],
    on_close: F,
) -> WindowPart<F, State>
where
    F: Fn(&mut State) + Send + Sync + 'static,
    State: 'static,
{
    WindowPart {
        part,
        fills,
        says: says.to_owned(),
        on_close,
        phantom: PhantomData,
    }
}

impl<F, State: 'static> ViewMarker for WindowPart<F, State> {}

impl<F, State> View<State, (), ViewCtx> for WindowPart<F, State>
where
    F: Fn(&mut State) + Send + Sync + 'static,
    State: 'static,
{
    type Element = Pod<WindowPartWidget>;
    type ViewState = ();

    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, Self::ViewState) {
        let widget = WindowPartWidget {
            part: self.part,
            fills: self.fills,
            says: self.says.clone(),
        };
        (ctx.with_action_widget(|ctx| ctx.create_pod(widget)), ())
    }

    fn rebuild(
        &self,
        prev: &Self,
        (): &mut Self::ViewState,
        _ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        _: &mut State,
    ) {
        element.widget.part = self.part;
        if self.fills != prev.fills {
            element.widget.fills = self.fills;
            element.ctx.request_render();
        }
        if self.says != prev.says {
            element.widget.says.clone_from(&self.says);
            element.ctx.request_accessibility_update();
        }
    }

    fn teardown(
        &self,
        (): &mut Self::ViewState,
        ctx: &mut ViewCtx,
        element: Mut<'_, Self::Element>,
    ) {
        ctx.teardown_action_source(element);
    }

    fn message(
        &self,
        (): &mut Self::ViewState,
        message: &mut MessageCtx,
        _: Mut<'_, Self::Element>,
        state: &mut State,
    ) -> MessageResult<()> {
        match message.take_message::<Closes>() {
            Some(_) => {
                (self.on_close)(state);
                MessageResult::Action(())
            }
            None => MessageResult::Stale,
        }
    }
}
