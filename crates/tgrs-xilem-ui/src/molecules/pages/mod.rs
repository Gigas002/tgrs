//! One page takes the place of another.

mod turn;

use std::{any::TypeId, marker::PhantomData};

use xilem::{
    Color, Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker},
    masonry::{
        accesskit::{Node, Role},
        core::{
            AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NewWidget, PaintCtx, PropertiesMut,
            PropertiesRef, RegisterCtx, Update, UpdateCtx, Widget, WidgetMut, WidgetPod,
        },
        imaging::Painter,
        kurbo::{Affine, Axis, Point, Size},
        layout::{LayoutSize, LenReq, Length, SizeDef},
    },
};

use self::turn::Place;
pub use self::turn::Turn;
use super::cover;

/// How many seconds it takes.
const TURN: f64 = 0.2;

/// What turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// Something of the page that comes.
    Comes,
    /// Something of the page before it.
    Goes,
    /// The cover of either.
    Cover,
}

impl Part {
    /// Where it is once `passed` of the time has, from 0 to 1.
    fn place(self, turn: Turn, passed: f64) -> Place {
        match self {
            Self::Comes => turn.page(passed),
            Self::Goes => turn.before(passed),
            Self::Cover => Place {
                y: -cover::HEIGHT * turn.uncovered(passed),
                ..Place::OWN
            },
        }
    }
}

/// The pages turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Turning {
    /// How.
    pub turn: Turn,
    /// For how many times now: with another number it begins again.
    pub times: u32,
}

/// The pages have turned, for so many times.
#[derive(Debug)]
pub struct Over(u32);

/// Widget of [`turning`].
pub struct TurningWidget {
    child: WidgetPod<dyn Widget>,
    part: Part,
    turning: Option<Turning>,
    /// For how many seconds.
    passed: f64,
    /// What is behind the page.
    behind: Color,
}

impl TurningWidget {
    fn place(&self) -> Place {
        self.turning.map_or(Place::OWN, |turning| {
            self.part.place(turning.turn, (self.passed / TURN).min(1.0))
        })
    }

    fn transform(&self) -> Affine {
        let Place { x, y, .. } = self.place();
        Affine::translate((x, y))
    }

    fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.child)
    }
}

impl Widget for TurningWidget {
    type Action = Over;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.child);
    }

    fn property_changed(&mut self, _ctx: &mut UpdateCtx<'_>, _property_type: TypeId) {}

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if let Update::WidgetAdded = event
            && self.turning.is_some()
        {
            ctx.set_transform(self.transform());
            ctx.request_anim_frame();
        }
    }

    fn on_anim_frame(
        &mut self,
        ctx: &mut UpdateCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        interval: u64,
    ) {
        let Some(turning) = self.turning else {
            return;
        };
        self.passed += interval as f64 * 1e-9;
        ctx.set_transform(self.transform());
        ctx.request_render();
        if self.passed < TURN {
            ctx.request_anim_frame();
        } else {
            ctx.submit_action::<Over>(Over(turning.times));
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

    /// Masonry cannot make a widget with children translucent: what is behind them goes over
    /// them instead.
    fn post_paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let hidden = (1.0 - self.place().seen) as f32;
        if hidden > 0.0 {
            let veil = self.behind.multiply_alpha(hidden);
            painter.fill(ctx.border_box(), veil).draw();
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
        ChildrenIds::from_slice(&[self.child.id()])
    }
}

/// View of [`turning`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct TurningView<V, F, State> {
    child: V,
    part: Part,
    turning: Option<Turning>,
    behind: Color,
    on_over: F,
    phantom: PhantomData<fn() -> State>,
}

/// `child` is this `part` of pages that turn, if they do, over nothing but the color `behind`.
/// `on_over` hears when they have, for which of the times.
pub fn turning<V, F, State>(
    child: V,
    part: Part,
    turning: Option<Turning>,
    behind: Color,
    on_over: F,
) -> TurningView<V, F, State>
where
    State: 'static,
    V: WidgetView<State>,
    F: Fn(&mut State, u32) + Send + Sync + 'static,
{
    TurningView {
        child,
        part,
        turning,
        behind,
        on_over,
        phantom: PhantomData,
    }
}

/// The child, in the path of a message to it.
const CHILD: ViewId = ViewId::new(0);

impl<V, F, State: 'static> ViewMarker for TurningView<V, F, State> {}

impl<Child, F, State> View<State, (), ViewCtx> for TurningView<Child, F, State>
where
    Child: WidgetView<State>,
    F: Fn(&mut State, u32) + Send + Sync + 'static,
    State: 'static,
{
    type Element = Pod<TurningWidget>;
    type ViewState = Child::ViewState;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let (child, state) = ctx.with_id(CHILD, |ctx| self.child.build(ctx, app_state));
        let child: NewWidget<Child::Widget> = child.new_widget;
        let widget = TurningWidget {
            child: child.erased().to_pod(),
            part: self.part,
            turning: self.turning,
            passed: 0.0,
            behind: self.behind,
        };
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
        let now = (self.part, self.turning, self.behind);
        if now != (prev.part, prev.turning, prev.behind) {
            let widget = &mut *element.widget;
            (widget.part, widget.behind) = (self.part, self.behind);
            if widget.turning != self.turning {
                widget.turning = self.turning;
                widget.passed = 0.0;
            }
            let transform = widget.transform();
            element.ctx.set_transform(transform);
            element.ctx.request_render();
            if self.turning.is_some() {
                element.ctx.request_anim_frame();
            }
        }
        let mut child = TurningWidget::child_mut(&mut element);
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
        let mut child = TurningWidget::child_mut(&mut element);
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
            return match message.take_message::<Over>() {
                Some(over) => {
                    (self.on_over)(app_state, over.0);
                    MessageResult::Action(())
                }
                None => MessageResult::Stale,
            };
        }
        let mut child = TurningWidget::child_mut(&mut element);
        self.child
            .message(view_state, message, child.downcast(), app_state)
    }
}
