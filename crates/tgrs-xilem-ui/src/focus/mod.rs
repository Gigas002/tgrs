//! Moving the keyboard focus from the app: Xilem has no view for it.
//!
//! [`focus_on`] wraps a text box and asks for the focus each time its request number
//! changes. Only a widget handling an event or an action may move the focus in Masonry, so
//! it asks with an action, which [`focus_scope`], once around the whole window, carries out.
//! It also tells the app when the text box gets and loses the focus, and sets of its text what
//! Xilem's own view of it can't.

use std::marker::PhantomData;

use xilem::{
    Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker},
    masonry::{
        accesskit::{Node, Role},
        core::{
            AccessCtx, ActionCtx, ChildrenIds, ErasedAction, LayoutCtx, MeasureCtx, NewWidget,
            PaintCtx, PropertiesMut, PropertiesRef, RegisterCtx, Update, UpdateCtx, Widget,
            WidgetId, WidgetMut, WidgetPod,
        },
        imaging::Painter,
        kurbo::{Axis, Point, Size},
        layout::{LayoutSize, LenReq, Length, SizeDef},
        parley::{LineHeight, StyleProperty},
        widgets::{Label, TextArea, TextInput},
    },
};

use crate::tokens::Face;

/// The widget that should have the focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusRequest(pub(crate) WidgetId);

/// The text box inside got (`true`) or lost the focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusMoved(bool);

/// Either end: asks for the focus, or moves it.
pub struct FocusWidget {
    child: WidgetPod<dyn Widget>,
    /// What to focus once it is in the window.
    asks: Option<WidgetId>,
    /// Tell when the focus comes and goes.
    tells: bool,
    /// Lines are as high as the letters need once it is in the window.
    tight: bool,
    /// The font of its placeholder once it is there, if it isn't Masonry's.
    hint: Option<Face>,
}

impl FocusWidget {
    fn new(child: NewWidget<impl Widget + ?Sized>) -> Self {
        Self {
            child: child.erased().to_pod(),
            asks: None,
            tells: false,
            tight: false,
            hint: None,
        }
    }

    fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.child)
    }
}

impl Widget for FocusWidget {
    type Action = FocusRequest;

    fn on_action(
        &mut self,
        ctx: &mut ActionCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        action: &ErasedAction,
        _source: WidgetId,
    ) {
        if let Some(FocusRequest(target)) = action.downcast_ref::<FocusRequest>() {
            ctx.set_focus(*target);
            ctx.set_handled();
        }
    }

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::WidgetAdded => {
                if let Some(target) = self.asks.take() {
                    ctx.submit_action::<FocusRequest>(FocusRequest(target));
                }
                let (tight, hint) = (self.tight, self.hint);
                if tight || hint.is_some() {
                    ctx.mutate_child_later(&mut self.child, move |mut input| {
                        let mut input = input.downcast();
                        if tight {
                            set_tight(&mut input, true);
                        }
                        if let Some(face) = hint {
                            set_hint(&mut input, face);
                        }
                    });
                }
            }
            Update::ChildFocusChanged(focused) if self.tells => {
                ctx.submit_untyped_action(Box::new(FocusMoved(*focused)));
            }
            _ => {}
        }
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.child);
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        ctx.compute_length(
            &mut self.child,
            len_req.into(),
            LayoutSize::maybe(axis.cross(), cross_length),
            axis,
            cross_length,
        )
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let child_size = ctx.compute_size(&mut self.child, SizeDef::fixed(size), size.into());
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

/// View of [`focus_scope`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct FocusScope<V, State, Action> {
    child: V,
    phantom: PhantomData<fn() -> (State, Action)>,
}

/// Carries out the focus requests of the [`focus_on`]s inside `child`.
pub fn focus_scope<V, State, Action>(child: V) -> FocusScope<V, State, Action>
where
    V: WidgetView<State, Action>,
    State: 'static,
    Action: 'static,
{
    FocusScope {
        child,
        phantom: PhantomData,
    }
}

impl<V, State: 'static, Action> ViewMarker for FocusScope<V, State, Action> {}

impl<Child, State, Action> View<State, Action, ViewCtx> for FocusScope<Child, State, Action>
where
    Child: WidgetView<State, Action>,
    State: 'static,
    Action: 'static,
{
    type Element = Pod<FocusWidget>;
    type ViewState = Child::ViewState;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let (child, state) = self.child.build(ctx, app_state);
        let pod = ctx.create_pod(FocusWidget::new(child.new_widget));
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
        let mut child = FocusWidget::child_mut(&mut element);
        self.child
            .rebuild(&prev.child, view_state, ctx, child.downcast(), app_state);
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        let mut child = FocusWidget::child_mut(&mut element);
        self.child.teardown(view_state, ctx, child.downcast());
    }

    fn message(
        &self,
        view_state: &mut Self::ViewState,
        message: &mut MessageCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        let mut child = FocusWidget::child_mut(&mut element);
        self.child
            .message(view_state, message, child.downcast(), app_state)
    }
}

/// Whether the lines of `input` are only as high as its letters need, in every font of a size.
fn set_tight(input: &mut WidgetMut<'_, TextInput>, tight: bool) {
    let mut area = TextInput::text_mut(input);
    let line = if tight {
        LineHeight::FontSizeRelative(1.25)
    } else {
        LineHeight::NORMAL
    };
    TextArea::insert_style(&mut area, StyleProperty::LineHeight(line));
}

/// Writes the placeholder of `input` in `face`, its lines as high as those of a tight text.
fn set_hint(input: &mut WidgetMut<'_, TextInput>, face: Face) {
    let mut label = TextInput::placeholder_mut(input);
    for style in [
        StyleProperty::FontFamily(face.family()),
        StyleProperty::FontSize(face.size),
        StyleProperty::FontWeight(face.weight),
        StyleProperty::LineHeight(LineHeight::FontSizeRelative(1.25)),
    ] {
        Label::insert_style(&mut label, style);
    }
}

/// The text box, in the path of a message to it.
const CHILD: ViewId = ViewId::new(0);

/// View of [`focus_on`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct FocusOn<V, F, State, Action> {
    request: u64,
    child: V,
    moved: F,
    tight: bool,
    hint: Option<Face>,
    caret: Option<usize>,
    phantom: PhantomData<fn() -> (State, Action)>,
}

impl<V, F, State, Action> FocusOn<V, F, State, Action> {
    /// The lines of its text are only as high as the letters need, in every font of a size.
    pub fn tight(self) -> Self {
        Self {
            tight: true,
            ..self
        }
    }

    /// What it is for is written in `face`, not in Masonry's own font: that of what is typed.
    pub fn hint(self, face: Face) -> Self {
        Self {
            hint: Some(face),
            ..self
        }
    }

    /// Where the caret goes, in bytes, whenever the text it gets isn't the one that was
    /// typed; at the end without it.
    pub fn caret(self, caret: Option<usize>) -> Self {
        Self { caret, ..self }
    }
}

/// Gives the text box `child` the focus each time `request` changes to a new number other
/// than 0, and at once when it is built with one. Calls `moved` with whether it has the
/// focus when that changes.
pub fn focus_on<V, F, State, Action>(
    request: u64,
    child: V,
    moved: F,
) -> FocusOn<V, F, State, Action>
where
    V: WidgetView<State, Action, Widget = TextInput>,
    F: Fn(&mut State, bool) -> Action + Send + Sync + 'static,
    State: 'static,
    Action: 'static,
{
    FocusOn {
        request,
        child,
        moved,
        tight: false,
        hint: None,
        caret: None,
        phantom: PhantomData,
    }
}

/// The part of `input` that takes the focus: its text area, its only child.
fn text_area(input: &TextInput) -> Option<WidgetId> {
    input.children_ids().first().copied()
}

fn text_of(input: &mut WidgetMut<'_, TextInput>) -> String {
    TextInput::text_mut(input).widget.text().to_string()
}

impl<V, F, State: 'static, Action> ViewMarker for FocusOn<V, F, State, Action> {}

impl<Child, F, State, Action> View<State, Action, ViewCtx> for FocusOn<Child, F, State, Action>
where
    Child: WidgetView<State, Action, Widget = TextInput>,
    F: Fn(&mut State, bool) -> Action + Send + Sync + 'static,
    State: 'static,
    Action: 'static,
{
    type Element = Pod<FocusWidget>;
    type ViewState = Child::ViewState;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let (child, state) = ctx.with_id(CHILD, |ctx| self.child.build(ctx, app_state));
        let asks = (self.request != 0)
            .then(|| text_area(&child.new_widget.widget))
            .flatten();
        let mut widget = FocusWidget::new(child.new_widget);
        widget.asks = asks;
        widget.tells = true;
        widget.tight = self.tight;
        widget.hint = self.hint;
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
        let target = {
            let mut child = FocusWidget::child_mut(&mut element);
            let mut input = child.downcast::<TextInput>();
            let typed = text_of(&mut input);
            ctx.with_id(CHILD, |ctx| {
                let input = input.reborrow_mut();
                self.child
                    .rebuild(&prev.child, view_state, ctx, input, app_state);
            });
            if self.tight != prev.tight {
                set_tight(&mut input, self.tight);
            }
            if let Some(face) = self.hint.filter(|_| self.hint != prev.hint) {
                set_hint(&mut input, face);
            }
            let text = text_of(&mut input);
            if let Some(caret) = self.caret
                && text != typed
                && text.is_char_boundary(caret)
            {
                let mut area = TextInput::text_mut(&mut input);
                TextArea::select_byte_range(&mut area, caret, caret);
            }
            text_area(input.widget)
        };
        if let Some(target) = target
            && self.request != 0
            && self.request != prev.request
        {
            element
                .ctx
                .submit_action::<FocusRequest>(FocusRequest(target));
        }
    }

    fn teardown(
        &self,
        view_state: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        let mut child = FocusWidget::child_mut(&mut element);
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
    ) -> MessageResult<Action> {
        // The child has a path of its own: its actions aren't this view's
        if message.take_first().is_none() {
            return match message.take_message::<FocusMoved>() {
                Some(moved) => MessageResult::Action((self.moved)(app_state, moved.0)),
                None => MessageResult::Stale,
            };
        }
        let mut child = FocusWidget::child_mut(&mut element);
        self.child
            .message(view_state, message, child.downcast(), app_state)
    }
}
