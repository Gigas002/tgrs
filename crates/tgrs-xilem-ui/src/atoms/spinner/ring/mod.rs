//! A part of a ring that turns.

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

use super::breathing;

#[cfg(test)]
mod tests;

/// How much of the ring there is, and how fast that turns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Turning {
    /// It is always as long.
    Steady,
    /// It grows and shrinks.
    Breathing,
    /// As long as this much of something is there, from 0 to 1.
    Loaded(f32),
}

impl Turning {
    /// Seconds after which it is as at first.
    fn period(self) -> f64 {
        match self {
            Self::Steady => 1.0,
            Self::Breathing => breathing::PERIOD,
            Self::Loaded(_) => 3.0,
        }
    }

    /// Where it begins and how long it is after so many `seconds`, in radians.
    fn arc(self, seconds: f64) -> [f64; 2] {
        /// How much of the ring a steady one is.
        const STEADY: f64 = 0.3125 * TAU;
        let turned = seconds / self.period() * TAU;
        match self {
            Self::Steady => [turned, STEADY],
            Self::Breathing => breathing::arc(seconds).map(|turns| turns * TAU),
            Self::Loaded(part) => [turned - FRAC_PI_2, length(part)],
        }
    }
}

/// How much of the ring there is for a `part` from 0 to 1, in radians: something for nothing, too,
/// as in Telegram Desktop (`RadialAnimation`).
fn length(part: f32) -> f64 {
    const LEAST: f64 = TAU / 360.0;
    LEAST + (TAU - LEAST) * f64::from(part.clamp(0.0, 1.0))
}

/// How much of something was there, and for how many seconds there is more.
#[derive(Debug, Clone, Copy)]
struct Growth {
    from: f32,
    since: f64,
}

impl Growth {
    /// Seconds it takes: half of the way in 350 ms, as in Telegram Desktop (`RadialAnimation`),
    /// and ever slower.
    const TAKES: f64 = 1.7;

    /// How much is to be seen of a ring that is to be as long as `part`.
    fn shown(self, part: f32) -> f32 {
        let left = 1.0 - (self.since / Self::TAKES).min(1.0);
        part + (self.from - part) * left.powi(3) as f32
    }
}

/// What is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// How much room it has.
    pub size: f64,
    /// From its middle to the middle of its line.
    pub radius: f64,
    /// How wide that is.
    pub line: f64,
    /// Its color.
    pub color: Color,
    /// How long it is, and how it turns.
    pub turning: Turning,
    /// It doesn't.
    pub still: bool,
}

/// Widget of [`ring()`].
pub struct RingWidget {
    look: Look,
    /// For how many seconds it has turned.
    turned: f64,
    /// How it came to be as long as that says.
    growth: Option<Growth>,
}

impl RingWidget {
    /// How long it is now, and how it turns.
    fn turning(&self) -> Turning {
        match (self.look.turning, self.growth) {
            (Turning::Loaded(part), Some(growth)) => Turning::Loaded(growth.shown(part)),
            (turning, _) => turning,
        }
    }

    /// So many seconds have passed.
    fn passes(&mut self, seconds: f64) {
        self.turned = (self.turned + seconds) % self.look.turning.period();
        if let Some(growth) = &mut self.growth {
            growth.since += seconds;
        }
    }

    /// It looks like that from now on, and grows if it is the same one of which there is more.
    fn becomes(&mut self, look: Look) {
        let now = match (self.turning(), look.turning) {
            (Turning::Loaded(from), Turning::Loaded(_)) if !look.still => Some(from),
            _ => None,
        };
        if self.look.turning != look.turning {
            self.growth = now.map(|from| Growth { from, since: 0.0 });
        }
        self.look = look;
    }
}

impl Widget for RingWidget {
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
        if self.look.still {
            return;
        }
        self.passes(interval as f64 * 1e-9);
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
            radius,
            line,
            color,
            ..
        } = self.look;
        let [start, length] = self.turning().arc(self.turned);
        let middle = ctx.content_box().center();
        let arc = Arc::new(middle, (radius, radius), start, length, 0.0);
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
        if let Turning::Loaded(part) = self.look.turning {
            node.set_min_numeric_value(0.0);
            node.set_max_numeric_value(1.0);
            node.set_numeric_value(f64::from(part));
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}

struct Ring<State> {
    look: Look,
    phantom: PhantomData<fn() -> State>,
}

/// A part of a ring that turns.
pub fn ring<State: 'static>(look: Look) -> impl WidgetView<State> + use<State> {
    Ring {
        look,
        phantom: PhantomData,
    }
}

impl<State: 'static> ViewMarker for Ring<State> {}

impl<State: 'static> View<State, (), ViewCtx> for Ring<State> {
    type Element = Pod<RingWidget>;
    type ViewState = ();

    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, Self::ViewState) {
        let widget = RingWidget {
            look: self.look,
            turned: 0.0,
            growth: None,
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
        element.widget.becomes(self.look);
        if prev.look.still {
            element.ctx.request_anim_frame();
        }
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
