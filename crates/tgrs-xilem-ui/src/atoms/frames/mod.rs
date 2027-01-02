//! Tells the app of each frame while something moves that is made of more than one widget, for
//! only widgets hear of frames.

use std::{any::TypeId, marker::PhantomData, time::Duration};

use xilem::{
    Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, View, ViewMarker},
    masonry::{
        accesskit::{Node, Role},
        core::{
            AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, PaintCtx, PropertiesMut, PropertiesRef,
            RegisterCtx, Update, UpdateCtx, Widget,
        },
        imaging::Painter,
        kurbo::{Axis, Size},
        layout::{LenReq, Length},
    },
};

/// This much time has passed since the last frame.
#[derive(Debug)]
pub struct Frame(Duration);

/// Widget of [`frames`]: nothing that can be seen.
pub struct FramesWidget {
    wanted: bool,
}

impl Widget for FramesWidget {
    type Action = Frame;

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn property_changed(&mut self, _ctx: &mut UpdateCtx<'_>, _property_type: TypeId) {}

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if let Update::WidgetAdded = event
            && self.wanted
        {
            ctx.request_anim_frame();
        }
    }

    fn on_anim_frame(
        &mut self,
        ctx: &mut UpdateCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        interval: u64,
    ) {
        if self.wanted {
            ctx.submit_action::<Frame>(Frame(Duration::from_nanos(interval)));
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

struct FramesView<F, State> {
    wanted: bool,
    on_frame: F,
    phantom: PhantomData<fn() -> State>,
}

/// While frames are `wanted`, `on_frame` hears of each, and how much time has passed since the one
/// before it.
pub fn frames<State: 'static, F>(
    wanted: bool,
    on_frame: F,
) -> impl WidgetView<State> + use<State, F>
where
    F: Fn(&mut State, Duration) + Send + Sync + 'static,
{
    FramesView {
        wanted,
        on_frame,
        phantom: PhantomData,
    }
}

impl<F, State: 'static> ViewMarker for FramesView<F, State> {}

impl<F, State> View<State, (), ViewCtx> for FramesView<F, State>
where
    F: Fn(&mut State, Duration) + Send + Sync + 'static,
    State: 'static,
{
    type Element = Pod<FramesWidget>;
    type ViewState = ();

    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, Self::ViewState) {
        let widget = FramesWidget {
            wanted: self.wanted,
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
        if self.wanted != prev.wanted {
            element.widget.wanted = self.wanted;
            if self.wanted {
                element.ctx.request_anim_frame();
            }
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
        match message.take_message::<Frame>() {
            Some(frame) => {
                (self.on_frame)(state, frame.0);
                MessageResult::Action(())
            }
            None => MessageResult::Stale,
        }
    }
}
