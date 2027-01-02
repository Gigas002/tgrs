//! A ring that shows how much of something is loaded.

use std::{
    any::TypeId,
    f64::consts::{FRAC_PI_2, TAU},
    marker::PhantomData,
};

use xilem::{
    Color, Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, View, ViewMarker},
    masonry::{
        accesskit::{Node, Role},
        core::{
            AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NoAction, PaintCtx, PropertiesMut,
            PropertiesRef, RegisterCtx, Update, UpdateCtx, Widget,
        },
        imaging::Painter,
        kurbo::{Arc, Axis, Cap, Size, Stroke},
        layout::{LenReq, Length},
    },
};

#[cfg(test)]
mod tests;

/// Seconds a turn takes.
const PERIOD: f64 = 3.0;

/// As much of a ring as is there of something that is loaded, a `part` from 0 to 1, to put on a
/// circle that is `size` wide; its line is `line` wide and as far from the edge as half of that. It turns, slower than a [`spinner`](super::spinner).
pub fn loaded<State: 'static>(
    size: f64,
    line: f64,
    part: f32,
    color: Color,
) -> impl WidgetView<State> + use<State> {
    let look = Look {
        size,
        line,
        part,
        color,
    };
    Ring {
        look,
        phantom: PhantomData,
    }
}

/// How much of the ring there is for a `part` from 0 to 1, in radians: something for nothing, too,
/// as in Telegram Desktop (`RadialAnimation`).
fn length(part: f32) -> f64 {
    const LEAST: f64 = TAU / 360.0;
    LEAST + (TAU - LEAST) * f64::from(part.clamp(0.0, 1.0))
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    /// How wide the circle is.
    size: f64,
    line: f64,
    part: f32,
    color: Color,
}

/// Widget of [`loaded`].
pub struct LoadedWidget {
    look: Look,
    /// How far it has turned, in turns.
    turned: f64,
}

impl Widget for LoadedWidget {
    type Action = NoAction;

    fn accepts_pointer_interaction(&self) -> bool {
        false
    }

    fn on_anim_frame(
        &mut self,
        ctx: &mut UpdateCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        interval: u64,
    ) {
        let passed = interval as f64 * 1e-9;
        self.turned = (self.turned + passed / PERIOD).fract();
        ctx.request_anim_frame();
        ctx.request_paint_only();
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn property_changed(&mut self, _ctx: &mut UpdateCtx<'_>, _property_type: TypeId) {}

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if let Update::WidgetAdded = event {
            ctx.request_anim_frame();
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
        Length::px(self.look.size)
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, _size: Size) {}

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let Look {
            size,
            line,
            part,
            color,
        } = self.look;
        let radius = size / 2.0 - line;
        let start = self.turned * TAU - FRAC_PI_2;
        let middle = ctx.content_box().center();
        let arc = Arc::new(middle, (radius, radius), start, length(part), 0.0);
        let line = Stroke::new(line).with_caps(Cap::Round);
        painter.stroke(arc, &line, color).draw();
    }

    fn accessibility_role(&self) -> Role {
        Role::ProgressIndicator
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        node.set_min_numeric_value(0.0);
        node.set_max_numeric_value(1.0);
        node.set_numeric_value(f64::from(self.look.part));
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}

struct Ring<State> {
    look: Look,
    phantom: PhantomData<fn() -> State>,
}

impl<State: 'static> ViewMarker for Ring<State> {}

impl<State: 'static> View<State, (), ViewCtx> for Ring<State> {
    type Element = Pod<LoadedWidget>;
    type ViewState = ();

    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, Self::ViewState) {
        let widget = LoadedWidget {
            look: self.look,
            turned: 0.0,
        };
        (ctx.create_pod(widget), ())
    }

    fn rebuild(
        &self,
        prev: &Self,
        (): &mut Self::ViewState,
        _ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        _: &mut State,
    ) {
        if self.look == prev.look {
            return;
        }
        element.widget.look = self.look;
        if self.look.size == prev.look.size {
            element.ctx.request_render();
        } else {
            element.ctx.request_layout();
        }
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
