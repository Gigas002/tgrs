//! What is dragged to size a panel.

use std::{any::TypeId, marker::PhantomData};

use xilem::{
    Color, Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, View, ViewMarker},
    masonry::{
        accesskit::{Node, Role},
        core::{
            AccessCtx, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, MeasureCtx, PaintCtx,
            PointerButton, PointerEvent, PropertiesMut, PropertiesRef, QueryCtx, RegisterCtx,
            Update, UpdateCtx, Widget,
        },
        imaging::Painter,
        kurbo::{Axis, Point, Size},
        layout::{Dim, LenReq, Length},
    },
    style::Style,
};

/// What is done with a [`splitter`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SplitterEvent {
    /// It was taken.
    Taken,
    /// It is this far right of where it was taken.
    Dragged(f64),
    /// It was clicked twice.
    Reset,
}

/// Widget of [`splitter`].
pub struct SplitterWidget {
    /// Its color, and that under the pointer or while it is dragged.
    fills: [Color; 2],
    /// Where in the window it was taken.
    from: Option<f64>,
}

impl Widget for SplitterWidget {
    type Action = SplitterEvent;

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn property_changed(&mut self, _ctx: &mut UpdateCtx<'_>, _property_type: TypeId) {}

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if let Update::HoveredChanged(_) | Update::ActiveChanged(_) = event {
            ctx.request_paint_only();
        }
    }

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        match event {
            PointerEvent::Down(event) if event.button == Some(PointerButton::Primary) => {
                ctx.set_handled();
                if event.state.count >= 2 {
                    self.from = None;
                    ctx.submit_action::<SplitterEvent>(SplitterEvent::Reset);
                    return;
                }
                ctx.capture_pointer();
                let place = ctx.local_position(event.state.position);
                // It moves itself, the window doesn't
                self.from = Some(ctx.to_window(place).x);
                ctx.submit_action::<SplitterEvent>(SplitterEvent::Taken);
            }
            PointerEvent::Move(event) if ctx.is_active() => {
                let place = ctx.local_position(event.current.position);
                if let Some(from) = self.from {
                    ctx.set_handled();
                    let by = ctx.to_window(place).x - from;
                    ctx.submit_action::<SplitterEvent>(SplitterEvent::Dragged(by));
                }
            }
            PointerEvent::Up(_) | PointerEvent::Cancel(_) => self.from = None,
            _ => {}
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
        let [usual, pointed] = self.fills;
        let fill = if ctx.is_hovered() || ctx.is_active() {
            pointed
        } else {
            usual
        };
        painter.fill(ctx.content_box(), fill).draw();
    }

    fn get_cursor(&self, _ctx: &QueryCtx<'_>, _pos: Point) -> CursorIcon {
        CursorIcon::ColResize
    }

    fn accessibility_role(&self) -> Role {
        Role::Splitter
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        _node: &mut Node,
    ) {
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}

/// View of [`splitter`].
struct SplitterView<F, State> {
    fills: [Color; 2],
    on_event: F,
    phantom: PhantomData<fn() -> State>,
}

/// Something `width` wide and as high as there is space to drag, in the first of `fills`, or in
/// the second under the pointer. `on_event` hears what is done with it.
pub fn splitter<State: 'static, F: Fn(&mut State, SplitterEvent) + Send + Sync + 'static>(
    width: f64,
    fills: [Color; 2],
    on_event: F,
) -> impl WidgetView<State> + use<State, F> {
    SplitterView {
        fills,
        on_event,
        phantom: PhantomData,
    }
    .dims((Length::px(width), Dim::Stretch))
}

impl<F, State: 'static> ViewMarker for SplitterView<F, State> {}

impl<F, State> View<State, (), ViewCtx> for SplitterView<F, State>
where
    F: Fn(&mut State, SplitterEvent) + Send + Sync + 'static,
    State: 'static,
{
    type Element = Pod<SplitterWidget>;
    type ViewState = ();

    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, Self::ViewState) {
        let widget = SplitterWidget {
            fills: self.fills,
            from: None,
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
        if self.fills != prev.fills {
            element.widget.fills = self.fills;
            element.ctx.request_render();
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
        match message.take_message::<SplitterEvent>() {
            Some(event) => {
                (self.on_event)(state, *event);
                MessageResult::Action(())
            }
            None => MessageResult::Stale,
        }
    }
}
