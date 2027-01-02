//! The edges of a window without a frame by the desktop, which it is sized by.

use std::any::TypeId;

use xilem::{
    Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, View, ViewMarker},
    masonry::{
        accesskit::{Node, Role},
        core::{
            AccessCtx, ChildrenIds, CursorIcon, EventCtx, LayoutCtx, MeasureCtx, NoAction,
            PaintCtx, PointerButton, PointerEvent, PropertiesMut, PropertiesRef, QueryCtx,
            RegisterCtx, ResizeDirection, UpdateCtx, Widget,
        },
        imaging::Painter,
        kurbo::{Axis, Point, Size},
        layout::{Dim, LenReq, Length, UnitPoint},
    },
    style::Style,
    view::{ZStackExt, ZStackItem},
};

#[cfg(test)]
mod tests;

/// How far an edge reaches into the window.
const WIDE: f64 = 5.0;
/// How far along the edges a corner does.
const CORNER: f64 = 12.0;

/// An edge of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

impl Edge {
    /// Where the window is sized to from `at` in this edge of it, which has this `size`.
    fn sizes(self, at: Point, size: Size) -> ResizeDirection {
        let (along, length) = match self {
            Self::Top | Self::Bottom => (at.x, size.width),
            Self::Left | Self::Right => (at.y, size.height),
        };
        let (first, last) = (along < CORNER, length - along < CORNER);
        match (self, first, last) {
            (Self::Top | Self::Left, true, _) => ResizeDirection::NorthWest,
            (Self::Top, _, true) | (Self::Right, true, _) => ResizeDirection::NorthEast,
            (Self::Bottom, true, _) | (Self::Left, _, true) => ResizeDirection::SouthWest,
            (Self::Bottom | Self::Right, _, true) => ResizeDirection::SouthEast,
            (Self::Top, ..) => ResizeDirection::North,
            (Self::Bottom, ..) => ResizeDirection::South,
            (Self::Left, ..) => ResizeDirection::West,
            (Self::Right, ..) => ResizeDirection::East,
        }
    }
}

/// Widget of each of the [`window_edges`]: as large as there is space.
pub struct WindowEdgeWidget(Edge);

impl Widget for WindowEdgeWidget {
    type Action = NoAction;

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn property_changed(&mut self, _ctx: &mut UpdateCtx<'_>, _property_type: TypeId) {}

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        if let PointerEvent::Down(event) = event
            && event.button == Some(PointerButton::Primary)
        {
            ctx.set_handled();
            let at = ctx.local_position(event.state.position);
            let direction = self.0.sizes(at, ctx.border_box().size());
            ctx.drag_resize_window(direction);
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
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        _painter: &mut Painter<'_>,
    ) {
    }

    fn get_cursor(&self, ctx: &QueryCtx<'_>, pos: Point) -> CursorIcon {
        match self.0.sizes(ctx.to_local(pos), ctx.border_box().size()) {
            ResizeDirection::North | ResizeDirection::South => CursorIcon::NsResize,
            ResizeDirection::East | ResizeDirection::West => CursorIcon::EwResize,
            ResizeDirection::NorthEast | ResizeDirection::SouthWest => CursorIcon::NeswResize,
            ResizeDirection::NorthWest | ResizeDirection::SouthEast => CursorIcon::NwseResize,
        }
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
        ChildrenIds::new()
    }
}

/// View of each of the [`window_edges`].
struct WindowEdge(Edge);

/// The edges of the window to size it by, each for the stack that is all of the window: a stack
/// of them alone would keep the pointer from what is under it.
pub fn window_edges<State: 'static>()
-> Vec<ZStackItem<impl WidgetView<State> + use<State>, State, ()>> {
    let wide = Dim::from(Length::px(WIDE));
    let edges = [
        (Edge::Top, UnitPoint::TOP),
        (Edge::Bottom, UnitPoint::BOTTOM),
        (Edge::Left, UnitPoint::LEFT),
        (Edge::Right, UnitPoint::RIGHT),
    ];
    let edges = edges.map(|(edge, at)| {
        let size = match edge {
            Edge::Top | Edge::Bottom => (Dim::Stretch, wide),
            Edge::Left | Edge::Right => (wide, Dim::Stretch),
        };
        WindowEdge(edge).dims(size).alignment(at)
    });
    edges.into()
}

impl ViewMarker for WindowEdge {}

impl<State: 'static> View<State, (), ViewCtx> for WindowEdge {
    type Element = Pod<WindowEdgeWidget>;
    type ViewState = ();

    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, Self::ViewState) {
        (ctx.create_pod(WindowEdgeWidget(self.0)), ())
    }

    fn rebuild(
        &self,
        _: &Self,
        (): &mut Self::ViewState,
        _: &mut ViewCtx,
        _: Mut<'_, Self::Element>,
        _: &mut State,
    ) {
    }

    fn teardown(&self, (): &mut Self::ViewState, _: &mut ViewCtx, _: Mut<'_, Self::Element>) {}

    fn message(
        &self,
        (): &mut Self::ViewState,
        _: &mut MessageCtx,
        _: Mut<'_, Self::Element>,
        _: &mut State,
    ) -> MessageResult<()> {
        MessageResult::Stale
    }
}
