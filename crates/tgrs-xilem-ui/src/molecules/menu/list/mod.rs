//! The entries of a menu in their box, with the reactions over them.

use std::any::TypeId;

use xilem::{
    Color,
    masonry::{
        accesskit::{self, Node, Role},
        core::{
            AccessCtx, AccessEvent, ActionCtx, ChildrenIds, CursorIcon, ErasedAction, EventCtx,
            LayoutCtx, MeasureCtx, NewWidget, PaintCtx, PointerButton, PointerEvent, PropertiesMut,
            PropertiesRef, QueryCtx, RegisterCtx, Update, UpdateCtx, Widget, WidgetId, WidgetMut,
            WidgetPod,
        },
        imaging::Painter,
        kurbo::{Affine, Axis, Point, Rect, Size, Stroke},
        layout::{LenReq, Length, SizeDef},
        properties::BoxShadow,
    },
};

use super::MenuEntry;
use crate::{
    arrange::whole_size,
    atoms::line::{LineWidget, Part},
    icons::{DrawingWidget, colored},
    tokens::{Control, Face, Theme},
};

/// From the arrow of an entry to the right end of the entry.
const ARROW_RIGHT: f64 = 6.0;
/// Between the reactions and the sides of a menu.
const REACTIONS: f64 = 6.0;
/// Width of a reaction to pick.
const REACTION: f64 = 30.0;
/// Between the reactions.
const REACTION_GAP: f64 = 4.0;
/// The line under them, with the space over and under it.
const LINE: f64 = 9.0;
/// How far the shadow is seen.
const SHADOW: f64 = 24.0;

/// Somebody presses this entry with something else than the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Clicked;

/// How the inside of an entry is laid out.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Inside {
    /// At its sides, and over and under it.
    padding: [f64; 2],
    icon: f64,
    gap: f64,
}

/// An entry: its icon, its text, and the arrow of one that opens a menu of its own.
struct EntryWidget {
    icon: Option<WidgetPod<dyn Widget>>,
    label: WidgetPod<dyn Widget>,
    arrow: Option<WidgetPod<dyn Widget>>,
    inside: Inside,
    says: String,
}

impl EntryWidget {
    fn new(entry: &MenuEntry, arrow: &'static str, theme: &Theme) -> Self {
        let (palette, sizes) = (&theme.palette, &theme.spacing);
        let style = theme.controls.get(Control::Menu);
        let color = if entry.danger {
            palette.danger
        } else {
            style.foreground.unwrap_or(palette.text_primary)
        };
        let own = palette.menu_icon;
        let own = Some(own).filter(|own| own.components[3] > 0.0 && !entry.danger);
        let drawn = |path, color| {
            NewWidget::new(DrawingWidget::new(colored(path, color)))
                .erased()
                .to_pod()
        };
        let label = LineWidget::new(
            vec![Part::new(entry.label.as_str(), color)],
            theme.faces.button,
        );
        Self {
            icon: entry.icon.map(|path| drawn(path, own.unwrap_or(color))),
            label: NewWidget::new(label).erased().to_pod(),
            arrow: (!entry.submenu.is_empty())
                .then(|| drawn(arrow, own.unwrap_or(palette.text_secondary))),
            inside: Inside {
                padding: style.padding.unwrap_or([12.0, 6.0]),
                icon: sizes.menu_icon_size,
                gap: sizes.menu_icon_gap,
            },
            says: entry.label.clone(),
        }
    }

    /// From its left to its text.
    fn before(&self) -> f64 {
        let Inside { padding, icon, gap } = self.inside;
        padding[0] + self.icon.as_ref().map_or(0.0, |_| icon + gap)
    }

    /// From its text to its right.
    fn after(&self) -> f64 {
        let arrow = |_| self.inside.icon + ARROW_RIGHT;
        self.inside.padding[0] + self.arrow.as_ref().map_or(0.0, arrow)
    }
}

impl Widget for EntryWidget {
    type Action = Clicked;

    fn accepts_pointer_interaction(&self) -> bool {
        false
    }

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        for child in [&mut self.icon, &mut self.arrow].into_iter().flatten() {
            ctx.register_child(child);
        }
        ctx.register_child(&mut self.label);
    }

    fn property_changed(&mut self, _ctx: &mut UpdateCtx<'_>, _property_type: TypeId) {}

    fn on_access_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &AccessEvent,
    ) {
        if event.action == accesskit::Action::Click {
            ctx.submit_action::<Clicked>(Clicked);
        }
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        _len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        let label = whole_size(ctx, &mut self.label);
        Length::px(match axis {
            Axis::Horizontal => self.before() + label.width + self.after(),
            Axis::Vertical => {
                let icons = self.icon.is_some() || self.arrow.is_some();
                let icon = if icons { self.inside.icon } else { 0.0 };
                label.height.max(icon) + self.inside.padding[1] * 2.0
            }
        })
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let (before, icon) = (self.before(), self.inside.icon);
        let mut put = |child: &mut WidgetPod<dyn Widget>, left: f64, own: Size| {
            let own = ctx.compute_size(child, SizeDef::fixed(own), own.into());
            ctx.run_layout(child, own);
            ctx.place_child(child, Point::new(left, (size.height - own.height) / 2.0));
        };
        let square = Size::new(icon, icon);
        if let Some(child) = &mut self.icon {
            put(child, self.inside.padding[0], square);
        }
        if let Some(child) = &mut self.arrow {
            put(child, size.width - ARROW_RIGHT - icon, square);
        }
        let label = whole_size(ctx, &mut self.label);
        let label = ctx.compute_size(&mut self.label, SizeDef::fixed(label), label.into());
        ctx.run_layout(&mut self.label, label);
        let top = (size.height - label.height) / 2.0;
        ctx.place_child(&mut self.label, Point::new(before, top));
    }

    fn paint(
        &mut self,
        _ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        _painter: &mut Painter<'_>,
    ) {
    }

    fn accessibility_role(&self) -> Role {
        Role::MenuItem
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        node.set_label(&*self.says);
        node.add_action(accesskit::Action::Click);
    }

    fn children_ids(&self) -> ChildrenIds {
        let icons = [&self.icon, &self.arrow].into_iter().flatten();
        let all = icons.chain([&self.label]);
        all.map(WidgetPod::id).collect()
    }
}

/// What the box of a menu looks like.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    min_width: f64,
    padding: [f64; 2],
    radius: f64,
    fill: Color,
    border: (f64, Color),
    shadow: Color,
    /// The line under the reactions.
    line: Color,
    entry_radius: f64,
    /// Behind the entry that is reached.
    reached: Color,
    reaction_radius: f64,
    /// Behind the reaction that is pointed at.
    pointed: Color,
}

impl Look {
    fn new(theme: &Theme) -> Self {
        let (palette, sizes) = (&theme.palette, &theme.spacing);
        let style = theme.controls.get(Control::Menu);
        let border = match style.line(palette) {
            (0.0, _) if style.border_width.is_none() => (1.0, palette.popover_border),
            own => own,
        };
        Self {
            min_width: sizes.menu_min_width,
            padding: [sizes.menu_padding_x, sizes.menu_padding_y],
            radius: style.radius.unwrap_or(10.0),
            fill: style.background.unwrap_or(palette.surface),
            border,
            shadow: palette.bg.multiply_alpha(0.5),
            line: palette.separator,
            entry_radius: sizes.menu_entry_radius,
            reached: style.hover.unwrap_or(palette.surface_elevated),
            reaction_radius: sizes.radius,
            pointed: palette.surface_elevated,
        }
    }
}

/// Something in the list that can be pressed, by its place among those of its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Spot {
    /// An emoji to react with.
    Reaction(usize),
    /// An entry.
    Entry(usize),
}

/// What somebody did in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Told {
    /// The pointer came to this entry.
    Pointed(usize),
    /// This was pressed.
    Pressed(Spot),
}

/// A menu, as large as it needs to be.
pub(super) struct ListWidget {
    reactions: Vec<WidgetPod<dyn Widget>>,
    entries: Vec<WidgetPod<dyn Widget>>,
    look: Look,
    /// Where each of them is.
    places: Vec<(Spot, Rect)>,
    /// The entry that is reached, with the keys or the pointer.
    reached: Option<usize>,
    /// What the pointer is over.
    pointed: Option<Spot>,
    /// What it was over when its button went down.
    held: Option<Spot>,
}

impl ListWidget {
    /// The menu with these `reactions` and `entries`, which have this `arrow` if they open one
    /// of their own; somebody is at the `reached` one.
    pub fn new(
        reactions: &[&'static str],
        entries: &[MenuEntry],
        arrow: &'static str,
        theme: &Theme,
        reached: Option<usize>,
    ) -> Self {
        let face = Face::new(None, (REACTION * 0.55) as f32, false);
        let color = theme.palette.text_primary;
        let reactions = reactions.iter().map(|emoji| {
            let emoji = LineWidget::new(vec![Part::new(*emoji, color)], face);
            NewWidget::new(emoji).erased().to_pod()
        });
        let entries = entries.iter().map(|entry| {
            let entry = EntryWidget::new(entry, arrow, theme);
            NewWidget::new(entry).erased().to_pod()
        });
        Self {
            reactions: reactions.collect(),
            entries: entries.collect(),
            look: Look::new(theme),
            places: Vec::new(),
            reached,
            pointed: None,
            held: None,
        }
    }

    /// Where the entry `at` that place is in it.
    pub fn place_of(&self, at: usize) -> Option<Rect> {
        let mut places = self.places.iter();
        places.find_map(|(spot, place)| (*spot == Spot::Entry(at)).then_some(*place))
    }

    /// Somebody is at this entry now.
    pub fn reach(this: &mut WidgetMut<'_, Self>, entry: Option<usize>) {
        if std::mem::replace(&mut this.widget.reached, entry) != entry {
            this.ctx.request_paint_only();
        }
    }

    /// How high the reactions are, with the line under them.
    const fn over(&self) -> f64 {
        if self.reactions.is_empty() {
            0.0
        } else {
            REACTION + LINE
        }
    }

    /// From the side of the menu to the reactions, which stay off it where the entries reach it.
    const fn inset(&self) -> f64 {
        self.look.padding[0].max(REACTIONS)
    }
}

impl Widget for ListWidget {
    type Action = Told;

    fn register_children(&mut self, ctx: &mut RegisterCtx<'_>) {
        for child in self.reactions.iter_mut().chain(&mut self.entries) {
            ctx.register_child(child);
        }
    }

    fn property_changed(&mut self, _ctx: &mut UpdateCtx<'_>, _property_type: TypeId) {}

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        if let Update::HoveredChanged(false) = event {
            self.pointed = None;
            ctx.request_paint_only();
        }
    }

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        let primary = |button: Option<PointerButton>| {
            button.is_none_or(|button| button == PointerButton::Primary)
        };
        let under = |ctx: &EventCtx<'_>, position| {
            let position = ctx.local_position(position);
            let mut places = self.places.iter();
            places.find_map(|(spot, place)| place.contains(position).then_some(*spot))
        };
        match event {
            PointerEvent::Move(event) => {
                let spot = under(ctx, event.current.position);
                if spot == self.pointed {
                    return;
                }
                self.pointed = spot;
                ctx.request_paint_only();
                if let Some(Spot::Entry(at)) = spot {
                    ctx.submit_action::<Told>(Told::Pointed(at));
                }
            }
            PointerEvent::Down(event) => {
                // Every other press closes the menu
                ctx.set_handled();
                if primary(event.button) {
                    self.held = under(ctx, event.state.position);
                }
            }
            PointerEvent::Up(event) if primary(event.button) => {
                let spot = under(ctx, event.state.position);
                if let (Some(held), true) = (self.held.take(), spot.is_some())
                    && spot == Some(held)
                {
                    ctx.submit_action::<Told>(Told::Pressed(held));
                }
            }
            _ => {}
        }
    }

    fn on_action(
        &mut self,
        ctx: &mut ActionCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        action: &ErasedAction,
        source: WidgetId,
    ) {
        let at = self.entries.iter().position(|entry| entry.id() == source);
        if let (Some(at), Some(Clicked)) = (at, action.downcast_ref()) {
            ctx.set_handled();
            ctx.submit_action::<Told>(Told::Pressed(Spot::Entry(at)));
        }
    }

    fn measure(
        &mut self,
        ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        _len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        let sizes = self.entries.iter_mut().map(|entry| whole_size(ctx, entry));
        let [x, y] = self.look.padding;
        let whole = sizes.fold(Size::ZERO, |all, one| {
            Size::new(all.width.max(one.width), all.height + one.height)
        });
        Length::px(match axis {
            Axis::Vertical => self.over() + whole.height + y * 2.0,
            Axis::Horizontal => {
                let count = self.reactions.len() as f64;
                let reactions = (count * (REACTION + REACTION_GAP) - REACTION_GAP).max(0.0);
                let reactions = reactions + self.inset() * 2.0;
                let entries = whole.width + x * 2.0;
                entries.max(reactions).max(self.look.min_width)
            }
        })
    }

    fn layout(&mut self, ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, size: Size) {
        let [x, y] = self.look.padding;
        let inset = self.inset();
        self.places.clear();
        for (at, emoji) in self.reactions.iter_mut().enumerate() {
            let own = whole_size(ctx, emoji);
            let own = ctx.compute_size(emoji, SizeDef::fixed(own), own.into());
            ctx.run_layout(emoji, own);
            let left = inset + at as f64 * (REACTION + REACTION_GAP);
            let place = Rect::from_origin_size((left, y), (REACTION, REACTION));
            let corner = place.center() - own.to_vec2() / 2.0;
            ctx.place_child(emoji, corner);
            self.places.push((Spot::Reaction(at), place));
        }
        let mut top = y + self.over();
        for (at, entry) in self.entries.iter_mut().enumerate() {
            let height = whole_size(ctx, entry).height;
            let own = Size::new(size.width - x * 2.0, height);
            let own = ctx.compute_size(entry, SizeDef::fixed(own), own.into());
            ctx.run_layout(entry, own);
            let place = Rect::from_origin_size((x, top), own);
            ctx.place_child(entry, place.origin());
            self.places.push((Spot::Entry(at), place));
            top += height;
        }
        ctx.set_paint_insets(SHADOW);
    }

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let look = self.look;
        let whole = ctx.border_box();
        let shape = whole.to_rounded_rect(look.radius);
        let shadow = BoxShadow::new(look.shadow, (0.0, 4.0)).blur(Length::px(8.0));
        shadow.paint(painter, Affine::IDENTITY, shape);
        painter.fill(shape, look.fill).draw();
        for (spot, place) in &self.places {
            let (radius, color) = match spot {
                Spot::Entry(at) if self.reached == Some(*at) => (look.entry_radius, look.reached),
                Spot::Reaction(_) if self.pointed == Some(*spot) => {
                    (look.reaction_radius, look.pointed)
                }
                _ => continue,
            };
            painter.fill(place.to_rounded_rect(radius), color).draw();
        }
        if !self.reactions.is_empty() {
            let [x, y] = look.padding;
            let top = y + REACTION + (LINE - 1.0) / 2.0;
            let line = Rect::new(x, top, whole.width() - x, top + 1.0);
            painter.fill(line, look.line).draw();
        }
        let (width, color) = look.border;
        if width > 0.0 {
            let middle = whole.inset(-width / 2.0);
            let around = middle.to_rounded_rect((look.radius - width / 2.0).max(0.0));
            painter.stroke(around, &Stroke::new(width), color).draw();
        }
    }

    fn get_cursor(&self, _ctx: &QueryCtx<'_>, _pos: Point) -> CursorIcon {
        if self.pointed.is_some() {
            CursorIcon::Pointer
        } else {
            CursorIcon::Default
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::Menu
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        _node: &mut Node,
    ) {
    }

    fn children_ids(&self) -> ChildrenIds {
        let children = self.reactions.iter().chain(&self.entries);
        children.map(WidgetPod::id).collect()
    }
}
