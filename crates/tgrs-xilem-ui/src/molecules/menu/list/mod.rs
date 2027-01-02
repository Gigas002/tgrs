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
        kurbo::{Affine, Axis, Circle, Insets, Point, Rect, Size, Stroke},
        layout::{LenReq, Length, SizeDef},
        properties::BoxShadow,
    },
};

use super::MenuEntry;
use crate::{
    arrange::whole_size,
    atoms::{
        line::{LineWidget, Part},
        ripple::{Ripple, Waves},
    },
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
/// How large an emoji's letter is that fills a space 1 wide.
pub(in crate::molecules) const EMOJI: f64 = 0.84;
/// How much larger one of a strip is under the pointer.
pub(in crate::molecules) const HOVERED: f64 = 1.24;
/// How far the strip stands out at the left of the narrowest menu.
const LEFT: f64 = 21.0;
/// The circle behind the arrow for more, and the arrow.
const MORE: [f64; 2] = [22.0, 24.0];
/// The circles between the strip and the menu: their radius, how far their middle is from the
/// right of the strip, and how far under it that is.
const CIRCLES: [[f64; 3]; 2] = [[7.0, 32.0, 0.0], [3.5, 27.5, 12.0]];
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

/// The reactions to choose from.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Reactions<'a> {
    pub emoji: &'a [&'static str],
    /// They are in a strip over the menu, with this SVG at its end.
    pub more: Option<&'static str>,
}

/// What a strip of reactions looks like.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Strip {
    height: f64,
    tile: f64,
    padding: f64,
    /// How far it stands out at the right of the menu, and how far it is over it.
    right: f64,
    gap: f64,
    fill: Color,
    more: Color,
}

impl Strip {
    fn new(theme: &Theme) -> Self {
        let (palette, sizes) = (&theme.palette, &theme.spacing);
        Self {
            height: sizes.reactions_height,
            tile: sizes.reactions_tile,
            padding: sizes.reactions_padding,
            right: sizes.reactions_right,
            gap: sizes.reactions_gap,
            fill: palette.reactions_bg,
            more: palette.reactions_more_bg,
        }
    }

    /// How wide it is with this `count` of tiles.
    const fn width(&self, count: usize) -> f64 {
        self.tile * count as f64 + self.padding * 2.0
    }

    fn paint(&self, painter: &mut Painter<'_>, place: Rect, shadow: Color) {
        let shape = place.to_rounded_rect(place.height() / 2.0);
        let shadow = BoxShadow::new(shadow, (0.0, 1.0)).blur(Length::px(3.0));
        shadow.paint(painter, Affine::IDENTITY, shape);
        painter.fill(shape, self.fill).draw();
        for [radius, right, under] in CIRCLES {
            let middle = (place.x1 - right, place.y1 + under);
            painter.fill(Circle::new(middle, radius), self.fill).draw();
        }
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
    /// The line under the reactions, and those between entries.
    line: Color,
    /// How thick those are, with the space over and under them.
    divide: [f64; 2],
    entry_radius: f64,
    /// Behind the entry that is reached.
    reached: Color,
    reaction_radius: f64,
    /// Behind the reaction that is pointed at.
    pointed: Color,
    /// What a press makes in an entry.
    ripple: Ripple,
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
            divide: [sizes.menu_line, sizes.menu_line_gap],
            entry_radius: sizes.menu_entry_radius,
            reached: style.hover.unwrap_or(palette.surface_elevated),
            reaction_radius: sizes.radius,
            pointed: palette.surface_elevated,
            ripple: theme.ripple(palette.menu_ripple),
        }
    }
}

/// Something in the list that can be pressed, by its place among those of its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Spot {
    /// An emoji to react with.
    Reaction(usize),
    /// The arrow for more of them.
    More,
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
    /// The emoji, and the arrow after them in a strip.
    reactions: Vec<WidgetPod<dyn Widget>>,
    /// They are in one.
    strip: Option<Strip>,
    entries: Vec<WidgetPod<dyn Widget>>,
    /// The entries with a line over them.
    divided: Vec<usize>,
    look: Look,
    /// Where each of them is.
    places: Vec<(Spot, Rect)>,
    /// The entry that is reached, with the keys or the pointer.
    reached: Option<usize>,
    /// What the pointer is over.
    pointed: Option<Spot>,
    /// What it was over when its button went down.
    held: Option<Spot>,
    /// What presses left in which entry.
    waves: (usize, Waves),
}

impl ListWidget {
    /// The menu with these `reactions` and `entries`, which have this `arrow` if they open one
    /// of their own; somebody is at the `reached` one.
    pub fn new(
        reactions: Reactions<'_>,
        entries: &[MenuEntry],
        arrow: &'static str,
        theme: &Theme,
        reached: Option<usize>,
    ) -> Self {
        let palette = &theme.palette;
        let letter = match reactions.more {
            Some(_) => theme.spacing.reactions_image * EMOJI,
            None => REACTION * 0.55,
        };
        let face = Face::new(None, letter as f32, false);
        let emoji = reactions.emoji.iter().map(|emoji| {
            let emoji = LineWidget::new(vec![Part::new(*emoji, palette.text_primary)], face);
            NewWidget::new(emoji).erased().to_pod()
        });
        let more = reactions.more.map(|path| {
            let arrow = DrawingWidget::new(colored(path, palette.reactions_more));
            NewWidget::new(arrow).erased().to_pod()
        });
        let divided = entries.iter().enumerate();
        let divided = divided.filter_map(|(at, entry)| entry.divided.then_some(at));
        let divided = divided.collect();
        let entries = entries.iter().map(|entry| {
            let entry = EntryWidget::new(entry, arrow, theme);
            NewWidget::new(entry).erased().to_pod()
        });
        Self {
            strip: reactions.more.map(|_| Strip::new(theme)),
            reactions: emoji.chain(more).collect(),
            entries: entries.collect(),
            divided,
            look: Look::new(theme),
            places: Vec::new(),
            reached,
            pointed: None,
            held: None,
            waves: (0, Waves::default()),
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

    /// How far the menu is from the sides of all that is there.
    pub fn around(&self) -> Insets {
        self.strip.map_or(Insets::ZERO, |strip| {
            Insets::new(LEFT, strip.height + strip.gap, strip.right, 0.0)
        })
    }

    /// The space for a reaction that is `at` this place among those in a strip.
    fn tile(&self, strip: Strip, at: usize, width: f64) -> Rect {
        let left = width - strip.width(self.reactions.len()) + strip.padding;
        let left = left + at as f64 * strip.tile;
        let top = (strip.height - strip.tile) / 2.0;
        Rect::from_origin_size((left, top), (strip.tile, strip.tile))
    }

    /// What is `at` this place is under the pointer, or not any more.
    fn grow(&mut self, ctx: &mut impl Grows, spot: Option<Spot>, pointed: bool) {
        let at = match spot {
            Some(Spot::Reaction(at)) => at,
            Some(Spot::More) => self.reactions.len() - 1,
            _ => return,
        };
        if self.strip.is_some() {
            ctx.grow(&mut self.reactions[at], if pointed { HOVERED } else { 1.0 });
        }
    }

    /// How high the reactions are in the menu, with the line under them.
    const fn over(&self) -> f64 {
        if self.reactions.is_empty() || self.strip.is_some() {
            0.0
        } else {
            REACTION + LINE
        }
    }

    /// How high a line between entries is, with the space around it.
    const fn line(&self) -> f64 {
        let [line, gap] = self.look.divide;
        line + gap * 2.0
    }

    /// From the side of the menu to the reactions, which stay off it where the entries reach it.
    const fn inset(&self) -> f64 {
        self.look.padding[0].max(REACTIONS)
    }
}

/// The contexts in which the pointer comes to a reaction, or leaves it.
trait Grows {
    /// `child` is as many times as large as it was made, around its middle.
    fn grow(&mut self, child: &mut WidgetPod<dyn Widget>, times: f64);
}

macro_rules! grows {
    ($($ctx:ident)*) => {$(
        impl Grows for $ctx<'_> {
            fn grow(&mut self, child: &mut WidgetPod<dyn Widget>, times: f64) {
                self.mutate_child_later(child, move |mut child| {
                    let middle = child.ctx.border_box().center();
                    child.set_transform(Affine::scale_about(times, middle));
                });
            }
        }
    )*};
}

grows!(EventCtx UpdateCtx);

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
            let before = self.pointed.take();
            self.grow(ctx, before, false);
            self.waves.1.release();
            ctx.request_anim_frame();
            ctx.request_paint_only();
        }
    }

    fn on_anim_frame(
        &mut self,
        ctx: &mut UpdateCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        interval: u64,
    ) {
        if self.waves.1.pass(interval as f64 * 1e-9) {
            ctx.request_anim_frame();
        }
        ctx.request_paint_only();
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
                let before = std::mem::replace(&mut self.pointed, spot);
                self.grow(ctx, before, false);
                self.grow(ctx, spot, true);
                ctx.request_paint_only();
                if let Some(Spot::Entry(at)) = spot {
                    ctx.submit_action::<Told>(Told::Pointed(at));
                }
            }
            PointerEvent::Down(event) => {
                // Every other press closes the menu
                ctx.set_handled();
                if !primary(event.button) {
                    return;
                }
                self.held = under(ctx, event.state.position);
                if let Some(Spot::Entry(at)) = self.held
                    && self.look.ripple != Ripple::NONE
                {
                    if self.waves.0 != at {
                        self.waves = (at, Waves::default());
                    }
                    self.waves.1.press(ctx.local_position(event.state.position));
                    ctx.request_anim_frame();
                }
            }
            PointerEvent::Up(event) if primary(event.button) => {
                self.waves.1.release();
                ctx.request_anim_frame();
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
        let around = self.around();
        Length::px(match axis {
            Axis::Vertical => {
                let lines = self.divided.len() as f64 * self.line();
                around.y0 + self.over() + whole.height + lines + y * 2.0
            }
            Axis::Horizontal if let Some(strip) = self.strip => {
                let least = strip.width(self.reactions.len());
                let menu = (whole.width + x * 2.0).max(self.look.min_width);
                least.max(around.x0 + menu + around.x1)
            }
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
        let around = self.around();
        self.places.clear();
        for at in 0..self.reactions.len() {
            let is_more = self.strip.is_some() && at + 1 == self.reactions.len();
            let place = match self.strip {
                Some(strip) => self.tile(strip, at, size.width),
                None => {
                    let left = inset + at as f64 * (REACTION + REACTION_GAP);
                    Rect::from_origin_size((left, y), (REACTION, REACTION))
                }
            };
            let child = &mut self.reactions[at];
            let own = if is_more {
                Size::new(MORE[1], MORE[1])
            } else {
                whole_size(ctx, child)
            };
            let own = ctx.compute_size(child, SizeDef::fixed(own), own.into());
            ctx.run_layout(child, own);
            ctx.place_child(child, place.center() - own.to_vec2() / 2.0);
            let spot = if is_more {
                Spot::More
            } else {
                Spot::Reaction(at)
            };
            self.places.push((spot, place));
        }
        let mut top = around.y0 + y + self.over();
        let menu = size.width - around.x0 - around.x1;
        let line = self.line();
        for (at, entry) in self.entries.iter_mut().enumerate() {
            if self.divided.contains(&at) {
                top += line;
            }
            let height = whole_size(ctx, entry).height;
            let own = Size::new(menu - x * 2.0, height);
            let own = ctx.compute_size(entry, SizeDef::fixed(own), own.into());
            ctx.run_layout(entry, own);
            let place = Rect::from_origin_size((around.x0 + x, top), own);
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
        let all = ctx.border_box();
        let around = self.around();
        let whole = Rect::new(
            all.x0 + around.x0,
            all.y0 + around.y0,
            all.x1 - around.x1,
            all.y1,
        );
        let shape = whole.to_rounded_rect(look.radius);
        let shadow = BoxShadow::new(look.shadow, (0.0, 4.0)).blur(Length::px(8.0));
        shadow.paint(painter, Affine::IDENTITY, shape);
        painter.fill(shape, look.fill).draw();
        for (spot, place) in &self.places {
            let (radius, color) = match spot {
                Spot::Entry(at) if self.reached == Some(*at) => (look.entry_radius, look.reached),
                Spot::Reaction(_) if self.strip.is_none() && self.pointed == Some(*spot) => {
                    (look.reaction_radius, look.pointed)
                }
                _ => continue,
            };
            painter.fill(place.to_rounded_rect(radius), color).draw();
        }
        let (at, waves) = &self.waves;
        if let Some(place) = self.place_of(*at) {
            waves.draw(&look.ripple, place, [look.entry_radius; 4], painter);
        }
        let [line, gap] = look.divide;
        for place in self.divided.iter().filter_map(|at| self.place_of(*at)) {
            let bottom = place.y0 - gap;
            let line = Rect::new(place.x0, bottom - line, place.x1, bottom);
            painter.fill(line, look.line).draw();
        }
        if !self.reactions.is_empty() && self.strip.is_none() {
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
        if let Some(strip) = self.strip {
            let left = all.x1 - strip.width(self.reactions.len());
            let place = Rect::new(left, all.y0, all.x1, all.y0 + strip.height);
            strip.paint(painter, place, look.shadow);
            let more = self.reactions.len() - 1;
            let pointed = self.pointed == Some(Spot::More);
            let radius = MORE[0] / 2.0 * if pointed { HOVERED } else { 1.0 };
            let middle = self.tile(strip, more, all.width()).center();
            painter.fill(Circle::new(middle, radius), strip.more).draw();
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
