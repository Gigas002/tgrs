//! A menu over the window, at what it is of. Where somebody is in it is known only here: the app
//! hears what they choose.

use std::{any::TypeId, marker::PhantomData};

use xilem::{
    Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, View, ViewMarker},
    masonry::{
        accesskit::{Node, Role},
        core::{
            AccessCtx, ActionCtx, ChildrenIds, ErasedAction, EventCtx, LayoutCtx, MeasureCtx,
            NewWidget, PaintCtx, PointerEvent, PropertiesMut, PropertiesRef, RegisterCtx,
            TextEvent, Update, UpdateCtx, Widget, WidgetId, WidgetMut, WidgetPod,
        },
        imaging::Painter,
        kurbo::{Axis, Point, Rect, Size, Vec2},
        layout::{Dim, LenReq, Length, SizeDef},
    },
    style::Style,
};

use crate::{arrange::whole_size, focus::FocusRequest, tokens::Theme};

mod list;
mod walk;

pub(super) use list::{EMOJI, HOVERED};
use list::{ListWidget, Reactions, Spot, Told};
use walk::{After, Key, Walk};

#[cfg(test)]
mod tests;

/// Between a menu and what it is at.
const GAP: f64 = 2.0;
/// Between a menu and the edges of the window.
const MARGIN: f64 = 8.0;

/// What an entry of a menu says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MenuEntry {
    /// The SVG before it.
    pub icon: Option<&'static str>,
    /// Its text.
    pub label: String,
    /// It destroys something.
    pub danger: bool,
    /// There is a line over it.
    pub divided: bool,
    /// The entries of the menu that it opens beside itself.
    pub submenu: Vec<Self>,
}

/// What is in a menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Menu {
    /// Emoji to react with, over the entries.
    pub reactions: Vec<&'static str>,
    /// Those are in a strip on their own over the menu, with this SVG at its end for more.
    pub more: Option<&'static str>,
    /// Its entries.
    pub entries: Vec<MenuEntry>,
    /// The SVG of the arrow of an entry with a menu of its own.
    pub arrow: &'static str,
}

/// What somebody chose in a menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuEvent {
    /// The reaction at this place.
    Reaction(usize),
    /// More of them.
    MoreReactions,
    /// The entry at the first place, or that at the second in its own menu.
    Entry(usize, Option<usize>),
    /// To close it.
    Close,
    /// `Escape` was pressed: to close it if that is true, or else its other menu has closed.
    Escape(bool),
}

/// Widget of [`menu`]: as large as the window.
pub struct MenuWidget {
    menu: Menu,
    /// What it is at.
    at: Rect,
    theme: Theme,
    list: WidgetPod<ListWidget>,
    /// The menu that is open beside the entry at that place.
    beside: Option<(usize, WidgetPod<ListWidget>)>,
    walk: Walk,
}

/// Where something as large as `size` is in a `window`: under what is `at` its place, or over that
/// where there is only space there.
fn under(at: Rect, size: Size, window: Size) -> Point {
    let below = at.y1 + GAP;
    let above = at.y0 - GAP - size.height;
    let fits = below + size.height + MARGIN <= window.height || above < MARGIN;
    within((at.x0, if fits { below } else { above }), size, window)
}

/// The same beside an `entry`: at its right, or at its left where there is only space there.
fn beside(entry: Rect, size: Size, window: Size) -> Point {
    let left = entry.x0 - size.width;
    let fits = entry.x1 + size.width + MARGIN <= window.width || left < MARGIN;
    within((if fits { entry.x1 } else { left }, entry.y0), size, window)
}

/// As near to that as all of it is in the `window`, and its top at least.
fn within((left, top): (f64, f64), size: Size, window: Size) -> Point {
    let inside = |from: f64, length: f64, space: f64| from.min(space - length - MARGIN).max(MARGIN);
    let left = inside(left, size.width, window.width);
    Point::new(left, inside(top, size.height, window.height))
}

/// The contexts that a menu can open in, or change what is reached.
trait Shows {
    fn forget(&mut self, list: WidgetPod<ListWidget>);
    fn lists_changed(&mut self);
    fn reach(&mut self, list: &mut WidgetPod<ListWidget>, entry: Option<usize>);
}

macro_rules! shows {
    ($($ctx:ident)*) => {$(
        impl Shows for $ctx<'_> {
            fn forget(&mut self, list: WidgetPod<ListWidget>) {
                self.remove_child(list);
            }

            fn lists_changed(&mut self) {
                self.children_changed();
            }

            fn reach(&mut self, list: &mut WidgetPod<ListWidget>, entry: Option<usize>) {
                self.mutate_child_later(list, move |mut list| ListWidget::reach(&mut list, entry));
            }
        }
    )*};
}

shows!(ActionCtx EventCtx);

impl MenuWidget {
    fn new(menu: Menu, at: Rect, theme: Theme, walk: Walk) -> Self {
        let list = |reactions, entries: &[_], reached| {
            let list = ListWidget::new(reactions, entries, menu.arrow, &theme, reached);
            NewWidget::new(list).to_pod()
        };
        let open = walk.entry.filter(|_| walk.open);
        let open = open.and_then(|at| Some((at, menu.entries.get(at)?)));
        let beside =
            open.map(|(at, entry)| (at, list(Reactions::default(), &entry.submenu, walk.beside)));
        let reactions = Reactions {
            emoji: &menu.reactions,
            more: menu.more,
        };
        let list = list(reactions, &menu.entries, walk.entry);
        Self {
            menu,
            at,
            theme,
            list,
            beside,
            walk,
        }
    }

    /// How many entries each entry has in a menu of its own.
    fn counts(&self) -> Vec<usize> {
        let entries = self.menu.entries.iter();
        entries.map(|entry| entry.submenu.len()).collect()
    }

    /// Shows where somebody is now.
    fn show(&mut self, ctx: &mut impl Shows) {
        let walk = self.walk;
        ctx.reach(&mut self.list, walk.entry);
        let open = walk.entry.filter(|_| walk.open);
        match &mut self.beside {
            Some((at, list)) if open == Some(*at) => return ctx.reach(list, walk.beside),
            None if open.is_none() => return,
            _ => {}
        }
        if let Some((_, before)) = self.beside.take() {
            ctx.forget(before);
        }
        self.beside = open.map(|at| {
            let entries = &self.menu.entries[at].submenu;
            let (none, arrow) = (Reactions::default(), self.menu.arrow);
            let list = ListWidget::new(none, entries, arrow, &self.theme, walk.beside);
            (at, NewWidget::new(list).to_pod())
        });
        ctx.lists_changed();
    }

    /// Says something else from now on. Somebody stays where they are if that is still there.
    fn replace(this: &mut WidgetMut<'_, Self>, menu: Menu, theme: Theme) {
        let before = this.widget.counts();
        let walk = this.widget.walk;
        let new = Self::new(menu, this.widget.at, theme, walk);
        let new = if new.counts() == before {
            new
        } else {
            Self::new(new.menu, new.at, new.theme, Walk::default())
        };
        let old = std::mem::replace(this.widget, new);
        this.ctx.remove_child(old.list);
        if let Some((_, list)) = old.beside {
            this.ctx.remove_child(list);
        }
        this.ctx.children_changed();
    }
}

/// Puts `list` at the `place` for its size, and says how far that is from the window's corner.
fn put(
    ctx: &mut LayoutCtx<'_>,
    list: &mut WidgetPod<ListWidget>,
    place: impl Fn(Size) -> Point,
) -> Vec2 {
    let own = whole_size(ctx, list);
    let own = ctx.compute_size(list, SizeDef::fixed(own), own.into());
    ctx.run_layout(list, own);
    let corner = place(own);
    ctx.place_child(list, corner);
    corner.to_vec2()
}

impl Widget for MenuWidget {
    type Action = MenuEvent;

    fn accepts_focus(&self) -> bool {
        true
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        ctx.register_child(&mut self.list);
        if let Some((_, list)) = &mut self.beside {
            ctx.register_child(list);
        }
    }

    fn property_changed(&mut self, _ctx: &mut UpdateCtx<'_>, _property_type: TypeId) {}

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if let Update::WidgetAdded = event {
            let own = FocusRequest(ctx.widget_id());
            ctx.submit_untyped_action(Box::new(own));
        }
    }

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        // The lists keep those on them
        if let PointerEvent::Down(_) = event {
            ctx.set_handled();
            ctx.submit_action::<MenuEvent>(MenuEvent::Close);
        }
    }

    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        let TextEvent::Keyboard(event) = event else {
            return;
        };
        let Some(key) = Key::of(event) else {
            return;
        };
        ctx.set_handled();
        let after = self.walk.follow(key, &self.counts());
        if after == After::Draw {
            self.show(ctx);
        }
        let told = match (after, self.walk.entry) {
            (After::Do, Some(entry)) => MenuEvent::Entry(entry, self.walk.beside),
            _ if key == Key::Close => MenuEvent::Escape(after == After::Close),
            _ => return,
        };
        ctx.submit_action::<MenuEvent>(told);
    }

    fn on_action(
        &mut self,
        ctx: &mut ActionCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        action: &ErasedAction,
        source: WidgetId,
    ) {
        let Some(told) = action.downcast_ref::<Told>() else {
            return;
        };
        ctx.set_handled();
        let (before, counts) = (self.walk, self.counts());
        let is_beside = source != self.list.id();
        let chosen = match *told {
            Told::Pointed(at) if is_beside => {
                self.walk.beside = Some(at);
                None
            }
            Told::Pointed(at) => {
                self.walk.point_at(at, counts[at] > 0);
                None
            }
            Told::Pressed(Spot::Reaction(at)) => Some(MenuEvent::Reaction(at)),
            Told::Pressed(Spot::More) => Some(MenuEvent::MoreReactions),
            Told::Pressed(Spot::Entry(at)) if is_beside => self
                .walk
                .entry
                .map(|entry| MenuEvent::Entry(entry, Some(at))),
            Told::Pressed(Spot::Entry(at)) if counts[at] > 0 => {
                self.walk.point_at(at, true);
                None
            }
            Told::Pressed(Spot::Entry(at)) => Some(MenuEvent::Entry(at, None)),
        };
        if self.walk != before {
            self.show(ctx);
        }
        if let Some(chosen) = chosen {
            ctx.submit_action::<MenuEvent>(chosen);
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

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, window: Size) {
        // The menu itself is there, whatever is around it
        let around = ctx.get_raw(&mut self.list).0.around();
        let mut at = self.at - Vec2::new(around.x0, 0.0);
        at.y1 -= around.y0;
        let corner = put(ctx, &mut self.list, |size| under(at, size, window));
        let entry = self.walk.entry;
        let entry = entry.and_then(|at| ctx.get_raw(&mut self.list).0.place_of(at));
        if let (Some(entry), Some((_, list))) = (entry, &mut self.beside) {
            put(ctx, list, |size| beside(entry + corner, size, window));
        }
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
        let beside = self.beside.iter().map(|(_, list)| list);
        let lists = std::iter::once(&self.list).chain(beside);
        lists.map(WidgetPod::id).collect()
    }
}

/// View of [`menu`].
struct MenuView<F, State> {
    menu: Menu,
    at: Rect,
    theme: Theme,
    on_event: F,
    phantom: PhantomData<fn() -> State>,
}

/// `menu` over all of the window, under what is `at` this place in it. A press beside it closes
/// it too. It has the focus while it is open.
pub fn menu<State, F>(
    menu: Menu,
    at: Rect,
    theme: Theme,
    on_event: F,
) -> impl WidgetView<State> + use<State, F>
where
    State: 'static,
    F: Fn(&mut State, MenuEvent) + Send + Sync + 'static,
{
    MenuView {
        menu,
        at,
        theme,
        on_event,
        phantom: PhantomData,
    }
    .dims((Dim::Stretch, Dim::Stretch))
}

impl<F, State: 'static> ViewMarker for MenuView<F, State> {}

impl<F, State> View<State, (), ViewCtx> for MenuView<F, State>
where
    State: 'static,
    F: Fn(&mut State, MenuEvent) + Send + Sync + 'static,
{
    type Element = Pod<MenuWidget>;
    type ViewState = ();

    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, Self::ViewState) {
        let widget = MenuWidget::new(self.menu.clone(), self.at, self.theme, Walk::default());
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
        if self.at != prev.at {
            element.widget.at = self.at;
            element.ctx.request_layout();
        }
        if self.menu == prev.menu && self.theme == prev.theme {
            return;
        }
        MenuWidget::replace(&mut element, self.menu.clone(), self.theme);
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
        app_state: &mut State,
    ) -> MessageResult<()> {
        match message.take_message::<MenuEvent>() {
            Some(event) => {
                (self.on_event)(app_state, *event);
                MessageResult::Action(())
            }
            None => MessageResult::Stale,
        }
    }
}
