//! Things under each other, or in rows like the words of a text, no wider than they need:
//! Masonry's `Flex` takes all the space there is, and has no second row.

use std::any::TypeId;

use xilem::{
    AnyWidgetView, Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, View, ViewId, ViewMarker, ViewPathTracker},
    masonry::{
        accesskit::{Node, Role},
        core::{
            AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NoAction, PaintCtx, PropertiesRef,
            RegisterCtx, UpdateCtx, Widget, WidgetMut, WidgetPod,
        },
        imaging::Painter,
        kurbo::{Axis, Insets, Point, Rect, Size},
        layout::{LayoutSize, LenReq, Length, SizeDef},
    },
    style::Style,
    view::sized_box,
};

#[cfg(test)]
mod tests;

/// Where something is in the width of all of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// From its left to its right.
    Whole,
    /// At its left.
    Start,
    /// At its right; in rows it is at the end of the last one, or in one more.
    End,
}

/// How something is there.
#[derive(Debug, Clone, Copy, PartialEq)]
struct How {
    place: Place,
    /// The space around it, less than none where it stands out.
    around: Insets,
    /// All of them are as wide as it needs.
    widens: bool,
    /// It isn't higher than this.
    highest: f64,
}

impl How {
    /// What something as large as `size` takes with the space around it.
    fn room(self, size: Size) -> Size {
        let around = self.around;
        let width = size.width + around.x0 + around.x1;
        let height = size.height + around.y0 + around.y1;
        Size::new(width.max(0.0), height.max(0.0))
    }
}

/// Something to arrange.
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct Item<State: 'static, Action: 'static = ()> {
    view: Box<AnyWidgetView<State, Action>>,
    how: How,
}

impl<State: 'static, Action: 'static> Item<State, Action> {
    /// `view` at this `place`.
    pub fn new(place: Place, view: impl WidgetView<State, Action>) -> Self {
        Self {
            view: view.boxed(),
            how: How {
                place,
                around: Insets::ZERO,
                widens: true,
                highest: f64::INFINITY,
            },
        }
    }

    /// With this space around it, or less than none for it to stand out of the others.
    pub const fn around(mut self, around: Insets) -> Self {
        self.how.around = around;
        self
    }

    /// Only as wide as the others of its column need, if `narrow`.
    pub const fn narrowed(mut self, narrow: bool) -> Self {
        self.how.widens = !narrow;
        self
    }

    /// Not higher than `most`.
    pub const fn at_most(mut self, most: f64) -> Self {
        self.how.highest = most;
        self
    }
}

/// How things are to each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    /// Under each other.
    Column,
    /// Beside each other, in as many rows as they need.
    Rows,
    /// Beside each other, and equally wide.
    Cells,
}

/// The widget of [`column()`], [`rows`] and [`cells`].
pub struct ArrangedWidget {
    children: Vec<(WidgetPod<dyn Widget>, How)>,
    way: Way,
    gap: f64,
    widest: f64,
}

/// Where things as large as `sizes` are in rows at most `width` wide, `gap` apart from each
/// other, and how large all of them are. The `last` one is at the end of the last row.
fn in_rows(sizes: &[Size], last: bool, gap: f64, width: f64) -> (Vec<Point>, Size) {
    let mut places: Vec<Point> = Vec::with_capacity(sizes.len());
    let (mut left, mut top, mut high, mut wide) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    for size in sizes {
        // Sizes are rounded
        if left > 0.0 && left + size.width > width + 0.01 {
            top += high + gap;
            (left, high) = (0.0, 0.0);
        }
        places.push(Point::new(left, top));
        wide = wide.max(left + size.width);
        left += size.width + gap;
        high = high.max(size.height);
    }
    let whole = Size::new(wide.min(width), top + high);
    if let (true, Some(place), Some(size)) = (last, places.last_mut(), sizes.last()) {
        let right = if width.is_finite() { width } else { wide };
        *place = Point::new(right - size.width, whole.height - size.height);
    }
    (places, whole)
}

impl ArrangedWidget {
    /// How large what is `at` that place is in a space `space` wide, without that around it.
    fn size_of<C: Measures>(&mut self, ctx: &mut C, at: usize, space: LenReq) -> Size {
        let (child, how) = &mut self.children[at];
        let beside = how.around.x0 + how.around.x1;
        let width = match space {
            LenReq::FitContent(space) => {
                let space = Length::px((space.get() - beside).max(0.0));
                if how.place == Place::Whole && self.way != Way::Rows {
                    space
                } else {
                    width_in(ctx, child, LenReq::FitContent(space))
                }
            }
            space => width_in(ctx, child, space),
        };
        let height = ctx.length(child, LenReq::MaxContent, Axis::Vertical, Some(width));
        Size::new(width.get(), height.get().min(how.highest))
    }

    /// The same with that.
    fn room_of<C: Measures>(&mut self, ctx: &mut C, at: usize, space: LenReq) -> Size {
        let size = self.size_of(ctx, at, space);
        self.children[at].1.room(size)
    }

    /// How wide each of the cells is that are `width` wide together.
    fn cell(&self, width: f64) -> f64 {
        let count = self.children.len().max(1) as f64;
        ((width - self.gap * (count - 1.0)) / count).max(0.0)
    }

    fn ends(&self) -> bool {
        let last = self.children.last();
        last.is_some_and(|(_, how)| how.place == Place::End)
    }

    fn child_mut<'t>(this: &'t mut WidgetMut<'_, Self>, at: usize) -> WidgetMut<'t, dyn Widget> {
        this.ctx.get_mut(&mut this.widget.children[at].0)
    }
}

/// Measuring a child, which two contexts can.
pub(crate) trait Measures {
    /// How long `child` is along `axis` in this `space`, when it is `across` wide the other way.
    fn length<W: Widget + ?Sized>(
        &mut self,
        child: &mut WidgetPod<W>,
        space: LenReq,
        axis: Axis,
        across: Option<Length>,
    ) -> Length;
}

/// How large all of `child` is.
pub(crate) fn whole_size<C: Measures, W: Widget + ?Sized>(
    ctx: &mut C,
    child: &mut WidgetPod<W>,
) -> Size {
    let width = ctx.length(child, LenReq::MaxContent, Axis::Horizontal, None);
    let height = ctx.length(child, LenReq::MaxContent, Axis::Vertical, Some(width));
    Size::new(width.get(), height.get())
}

/// How wide `child` is where there are `space` pixels: not all of them if it needs less, which
/// Masonry's `Flex` takes.
fn width_in<C: Measures>(ctx: &mut C, child: &mut WidgetPod<dyn Widget>, space: LenReq) -> Length {
    let width = ctx.length(child, space, Axis::Horizontal, None);
    match space {
        LenReq::FitContent(space) if width.get() >= space.get() => {
            let whole = ctx.length(child, LenReq::MaxContent, Axis::Horizontal, None);
            whole.min(space)
        }
        _ => width,
    }
}

impl Measures for MeasureCtx<'_> {
    fn length<W: Widget + ?Sized>(
        &mut self,
        child: &mut WidgetPod<W>,
        space: LenReq,
        axis: Axis,
        across: Option<Length>,
    ) -> Length {
        let context = LayoutSize::maybe(axis.cross(), across);
        self.compute_length(child, space.into(), context, axis, across)
    }
}

impl Measures for LayoutCtx<'_> {
    fn length<W: Widget + ?Sized>(
        &mut self,
        child: &mut WidgetPod<W>,
        space: LenReq,
        axis: Axis,
        across: Option<Length>,
    ) -> Length {
        let context = LayoutSize::maybe(axis.cross(), across);
        self.compute_length(child, space.into(), context, axis, across)
    }
}

impl Widget for ArrangedWidget {
    type Action = NoAction;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        for (child, _) in &mut self.children {
            ctx.register_child(child);
        }
    }

    fn property_changed(&mut self, _ctx: &mut UpdateCtx<'_>, _property_type: TypeId) {}

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        let children = 0..self.children.len();
        if self.way == Way::Cells {
            let cell = cross_length.map(|width| self.cell(width.get()));
            let space = match (axis, len_req) {
                (Axis::Vertical, _) => cell.map_or(LenReq::MaxContent, |width| {
                    LenReq::FitContent(Length::px(width))
                }),
                (_, LenReq::MinContent) => LenReq::MinContent,
                _ => LenReq::MaxContent,
            };
            let sizes = children.map(|at| self.room_of(ctx, at, space));
            return Length::px(match axis {
                Axis::Vertical => sizes.map(|size| size.height).fold(0.0, f64::max),
                Axis::Horizontal => {
                    let widest = sizes.map(|size| size.width).fold(0.0, f64::max);
                    let count = self.children.len();
                    widest * count as f64 + self.gap * count.saturating_sub(1) as f64
                }
            });
        }
        let space = match axis {
            Axis::Horizontal => len_req,
            Axis::Vertical => cross_length.map_or(LenReq::MaxContent, LenReq::FitContent),
        };
        if self.way == Way::Rows {
            let sizes: Vec<_> = children.map(|at| self.room_of(ctx, at, space)).collect();
            let width = match space {
                LenReq::FitContent(space) => space.get(),
                LenReq::MinContent => 0.0,
                LenReq::MaxContent => f64::INFINITY,
            };
            let (_, whole) = in_rows(&sizes, self.ends(), self.gap, width);
            return Length::px(match (axis, space) {
                (Axis::Vertical, _) => whole.height,
                // As the widest of them
                (_, LenReq::MinContent) => sizes.iter().map(|s| s.width).fold(0.0, f64::max),
                _ => whole.width,
            });
        }
        if axis == Axis::Vertical {
            let gaps = self.gap * children.len().saturating_sub(1) as f64;
            let all: f64 = children.map(|at| self.room_of(ctx, at, space).height).sum();
            return Length::px(all + gaps);
        }
        let wide = self.children.iter_mut().filter(|(_, how)| how.widens);
        let widths = wide.map(|(child, how)| {
            let beside = how.around.x0 + how.around.x1;
            let space = match len_req {
                LenReq::FitContent(space) => {
                    LenReq::FitContent(Length::px((space.get() - beside).max(0.0)))
                }
                other => other,
            };
            width_in(ctx, child, space).get() + beside
        });
        Length::px(widths.fold(0.0, f64::max).min(self.widest))
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let wide = match self.way {
            Way::Column | Way::Rows => size.width,
            Way::Cells => self.cell(size.width),
        };
        let space = LenReq::FitContent(Length::px(wide));
        let children = 0..self.children.len();
        let sizes: Vec<_> = children.map(|at| self.size_of(ctx, at, space)).collect();
        let rooms: Vec<_> = sizes
            .iter()
            .zip(&self.children)
            .map(|(size, (_, how))| how.room(*size))
            .collect();
        let places: Vec<_> = match self.way {
            Way::Rows => in_rows(&rooms, self.ends(), self.gap, size.width).0,
            Way::Cells => {
                let left = |at| at as f64 * (wide + self.gap);
                (0..rooms.len())
                    .map(|at| Point::new(left(at), 0.0))
                    .collect()
            }
            Way::Column => {
                let mut top = 0.0;
                let places = rooms.iter().zip(&self.children).map(|(room, (_, how))| {
                    let left = match how.place {
                        Place::Whole | Place::Start => 0.0,
                        Place::End => size.width - room.width,
                    };
                    let place = Point::new(left, top);
                    top += room.height + self.gap;
                    place
                });
                places.collect()
            }
        };
        for (at, (child, how)) in self.children.iter_mut().enumerate() {
            let size = ctx.compute_size(child, SizeDef::fixed(sizes[at]), sizes[at].into());
            ctx.run_layout(child, size);
            let place = places[at] + (how.around.x0, how.around.y0);
            ctx.place_child(child, place);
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
        self.children.iter().map(|(child, _)| child.id()).collect()
    }
}

/// View of [`column()`], [`rows`] and [`cells`].
#[must_use = "View values do nothing unless provided to Xilem."]
pub struct Arranged<State: 'static, Action: 'static> {
    items: Vec<Item<State, Action>>,
    way: Way,
    gap: f64,
    widest: f64,
}

/// `items` under each other, `gap` apart, as wide as the widest of them.
pub fn column<State: 'static, Action: 'static>(
    gap: f64,
    items: Vec<Item<State, Action>>,
) -> Arranged<State, Action> {
    Arranged {
        items,
        way: Way::Column,
        gap,
        widest: f64::INFINITY,
    }
}

/// Each of `items` where its rectangle is, in a space of this `size`.
pub fn placed<State: 'static, Action: 'static>(
    size: Size,
    items: impl IntoIterator<Item = (Rect, Box<AnyWidgetView<State, Action>>)>,
) -> impl WidgetView<State, Action> {
    let items = items.into_iter().map(|(at, view)| {
        let sides = (Length::px(at.width()), Length::px(at.height()));
        // None of them takes a height of its own, so each begins at the top
        let around = Insets::new(at.x0, at.y0, 0.0, -at.y1);
        Item::new(Place::Start, sized_box(view).dims(sides)).around(around)
    });
    let sides = (Length::px(size.width), Length::px(size.height));
    sized_box(column(0.0, items.collect())).dims(sides)
}

/// `items` beside each other, `gap` apart, in as many rows as they need.
pub fn rows<State: 'static, Action: 'static>(
    gap: f64,
    items: Vec<Item<State, Action>>,
) -> Arranged<State, Action> {
    Arranged {
        items,
        way: Way::Rows,
        gap,
        widest: f64::INFINITY,
    }
}

/// `items` beside each other, `gap` apart and equally wide: as the widest of them, or less where
/// there is no room for that.
pub fn cells<State: 'static, Action: 'static>(
    gap: f64,
    items: Vec<Item<State, Action>>,
) -> Arranged<State, Action> {
    Arranged {
        items,
        way: Way::Cells,
        gap,
        widest: f64::INFINITY,
    }
}

impl<State: 'static, Action: 'static> Arranged<State, Action> {
    /// Not wider than `most`, if they are a column.
    pub const fn at_most(mut self, most: f64) -> Self {
        self.widest = most;
        self
    }
}

type AnyState<State, Action> =
    <Box<AnyWidgetView<State, Action>> as View<State, Action, ViewCtx>>::ViewState;

impl<State: 'static, Action: 'static> ViewMarker for Arranged<State, Action> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx> for Arranged<State, Action> {
    type Element = Pod<ArrangedWidget>;
    type ViewState = Vec<AnyState<State, Action>>;

    fn build(&self, ctx: &mut ViewCtx, app_state: &mut State) -> (Self::Element, Self::ViewState) {
        let mut children = Vec::with_capacity(self.items.len());
        let mut states = Vec::with_capacity(self.items.len());
        for (at, item) in self.items.iter().enumerate() {
            let (child, state) = built(ctx, at, item, app_state);
            children.push((child, item.how));
            states.push(state);
        }
        let widget = ArrangedWidget {
            children,
            way: self.way,
            gap: self.gap,
            widest: self.widest,
        };
        (ctx.create_pod(widget), states)
    }

    fn rebuild(
        &self,
        prev: &Self,
        states: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) {
        let same = |at: usize| self.items[at].how == prev.items[at].how;
        let kept = self.items.len().min(prev.items.len());
        let changed = (self.way, self.gap, self.widest) != (prev.way, prev.gap, prev.widest)
            || self.items.len() != prev.items.len()
            || !(0..kept).all(same);
        if changed {
            (element.widget.way, element.widget.gap) = (self.way, self.gap);
            element.widget.widest = self.widest;
            element.ctx.request_layout();
        }
        for (at, item) in self.items.iter().enumerate().take(kept) {
            element.widget.children[at].1 = item.how;
            let mut child = ArrangedWidget::child_mut(&mut element, at);
            ctx.with_id(id_of(at), |ctx| {
                let child = child.downcast();
                item.view
                    .rebuild(&prev.items[at].view, &mut states[at], ctx, child, app_state);
            });
        }
        for (at, item) in self.items.iter().enumerate().skip(kept) {
            let (child, state) = built(ctx, at, item, app_state);
            let child = (child, item.how);
            element.widget.children.push(child);
            element.ctx.children_changed();
            states.push(state);
        }
        for at in (kept..prev.items.len()).rev() {
            torn_down(&prev.items[at], &mut states[at], ctx, &mut element, at);
            states.pop();
            if let Some((child, _)) = element.widget.children.pop() {
                element.ctx.remove_child(child);
            }
        }
    }

    fn teardown(
        &self,
        states: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
    ) {
        for (at, item) in self.items.iter().enumerate() {
            torn_down(item, &mut states[at], ctx, &mut element, at);
        }
    }

    fn message(
        &self,
        states: &mut Self::ViewState,
        message: &mut MessageCtx,
        mut element: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        let at = message.take_first().map(|id| id.routing_id() as usize);
        let Some((at, item)) = at.and_then(|at| Some((at, self.items.get(at)?))) else {
            return MessageResult::Stale;
        };
        let mut child = ArrangedWidget::child_mut(&mut element, at);
        let child = child.downcast();
        item.view
            .message(&mut states[at], message, child, app_state)
    }
}

/// The item `at` that place, in the path of a message to it.
fn id_of(at: usize) -> ViewId {
    ViewId::new(at as u64)
}

fn built<State: 'static, Action: 'static>(
    ctx: &mut ViewCtx,
    at: usize,
    item: &Item<State, Action>,
    app_state: &mut State,
) -> (WidgetPod<dyn Widget>, AnyState<State, Action>) {
    let (child, state) = ctx.with_id(id_of(at), |ctx| item.view.build(ctx, app_state));
    (child.new_widget.erased().to_pod(), state)
}

fn torn_down<State: 'static, Action: 'static>(
    item: &Item<State, Action>,
    state: &mut AnyState<State, Action>,
    ctx: &mut ViewCtx,
    element: &mut WidgetMut<'_, ArrangedWidget>,
    at: usize,
) {
    let mut child = ArrangedWidget::child_mut(element, at);
    ctx.with_id(id_of(at), |ctx| {
        item.view.teardown(state, ctx, child.downcast());
    });
}
