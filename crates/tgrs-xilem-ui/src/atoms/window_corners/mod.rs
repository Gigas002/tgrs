//! Takes away what is drawn in the corners of a window, which are round then. That is only
//! seen if the window may be transparent.

use std::any::TypeId;

use xilem::{
    Color, Pod, ViewCtx,
    core::{MessageCtx, MessageResult, Mut, View, ViewMarker},
    masonry::{
        accesskit::{Node, Role},
        core::{
            AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NoAction, PaintCtx, PropertiesRef,
            RegisterCtx, UpdateCtx, Widget,
        },
        imaging::{Composite, Painter},
        kurbo::{Axis, Rect, Shape, Size},
        layout::{LenReq, Length},
        peniko::{BlendMode, Compose, Fill, Mix},
    },
};

/// As round as those of Telegram Desktop.
const RADIUS: f64 = 6.0;

/// Takes away what is outside of the round corners of `window`.
fn cut(window: Rect, painter: &mut Painter<'_>) {
    let mut outside = window.to_path(0.1);
    outside.extend(window.to_rounded_rect(RADIUS).path_elements(0.01));
    let away = BlendMode::new(Mix::Normal, Compose::DestOut);
    painter
        .fill(outside, Color::BLACK)
        .fill_rule(Fill::EvenOdd)
        .composite(Composite::new(away, 1.0))
        .draw();
}

/// Widget of [`window_corners`]: as large as the window.
pub struct WindowCornersWidget;

impl Widget for WindowCornersWidget {
    type Action = NoAction;

    fn accepts_pointer_interaction(&self) -> bool {
        false
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn property_changed(&mut self, _ctx: &mut UpdateCtx<'_>, _property_type: TypeId) {}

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
        cut(ctx.border_box(), painter);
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

/// View of [`window_corners`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct WindowCorners;

/// What makes the corners of the window round, over all that is in it.
pub fn window_corners() -> WindowCorners {
    WindowCorners
}

impl ViewMarker for WindowCorners {}

impl<State: 'static> View<State, (), ViewCtx> for WindowCorners {
    type Element = Pod<WindowCornersWidget>;
    type ViewState = ();

    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, Self::ViewState) {
        (ctx.create_pod(WindowCornersWidget), ())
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
