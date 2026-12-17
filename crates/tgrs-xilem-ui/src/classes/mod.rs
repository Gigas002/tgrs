//! Masonry CSS-like class attachment for Xilem views.
//!
//! Attaching a class (e.g. `"chat-row"`, `"icon-btn"`) enables Masonry's native
//! [`xilem::masonry::core::PropertyStack`] hover, active, and focus styles without
//! triggering any Xilem view rebuilds on pointer movement.

use std::marker::PhantomData;

use xilem::{
    Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, View, ViewMarker},
};

/// A view wrapper that attaches a static Masonry style class to its child widget.
pub struct WithClass<V, State, Action> {
    class: &'static str,
    child: V,
    phantom: PhantomData<fn() -> (State, Action)>,
}

/// Extension trait adding `.with_class("...")` to any Xilem [`WidgetView`].
pub trait ClassExt<State: 'static, Action: 'static>: WidgetView<State, Action> + Sized {
    /// Attaches a Masonry CSS-like class name for `PropertyStack` selector matching.
    fn with_class(self, class: &'static str) -> WithClass<Self, State, Action> {
        WithClass {
            class,
            child: self,
            phantom: PhantomData,
        }
    }
}

impl<State, Action, V> ClassExt<State, Action> for V
where
    State: 'static,
    Action: 'static,
    V: WidgetView<State, Action> + Sized,
{
}

impl<V, State: 'static, Action> ViewMarker for WithClass<V, State, Action> {}

impl<Child, State, Action> View<State, Action, ViewCtx> for WithClass<Child, State, Action>
where
    Child: WidgetView<State, Action>,
    State: 'static,
    Action: 'static,
{
    type Element = Pod<Child::Widget>;
    type ViewState = Child::ViewState;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let (mut child_pod, child_state) = self.child.build(ctx, app_state);
        child_pod.new_widget.classes.insert(self.class.to_owned());
        (child_pod, child_state)
    }

    fn rebuild(
        &self,
        prev: &Self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        self.child.rebuild(
            &prev.child,
            view_state,
            ctx,
            element.reborrow_mut(),
            app_state,
        );
        if self.class != prev.class {
            element.ctx.remove_class(prev.class);
            element.ctx.add_class(self.class);
        }
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        element: Mut<'_, Self::Element>,
    ) {
        self.child.teardown(view_state, ctx, element);
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        self.child.message(view_state, message, element, app_state)
    }
}
