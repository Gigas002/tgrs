//! A code with a cell for each of its digits, as Telegram Desktop's `intro_code_input` has it.
//! All of them together have the focus, and one of them is the one that the next digit goes to.

use std::{any::TypeId, marker::PhantomData};

use xilem::{
    Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, View, ViewMarker},
    masonry::{
        accesskit::{Node, Role},
        core::{
            AccessCtx, ArcStr, BrushIndex, ChildrenIds, EventCtx, LayoutCtx, MeasureCtx, PaintCtx,
            PointerButton, PointerEvent, PropertiesMut, PropertiesRef, RegisterCtx, StyleProperty,
            TextEvent, Update, UpdateCtx, Widget,
            keyboard::{Key, NamedKey},
            render_text,
        },
        imaging::Painter,
        kurbo::{Affine, Axis, Rect, Size, Stroke},
        layout::{LenReq, Length},
    },
};

use crate::{focus::FocusRequest, tokens::Theme};

#[cfg(test)]
mod tests;

/// Width and height of a cell.
const CELL: Size = Size::new(40.0, 50.0);
/// Between two of them.
const GAP: f64 = 10.0;
/// Around what is in a cell.
const LINE: f64 = 2.0;
/// The corners of a cell.
const RADIUS: f64 = 8.0;
/// How many seconds a digit needs to come.
const DIGIT: f64 = 0.12;
/// How many seconds a cell is shaken for.
const SHAKE: f64 = 0.3;

/// One cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cell {
    /// What is in it.
    pub digit: Option<char>,
    /// How often it was shaken; it is once more whenever that changes.
    pub shaken: u32,
}

/// All of them.
#[derive(Debug, Clone, PartialEq)]
pub struct Cells {
    /// One after the other.
    pub cells: Vec<Cell>,
    /// The one that the next digit goes to.
    pub active: usize,
    /// The code was wrong.
    pub wrong: bool,
    /// What they are for.
    pub name: ArcStr,
    /// They get the focus when this changes to another number than 0.
    pub focus: u64,
}

/// What is done to them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CellsEvent {
    /// A press on this one.
    Press(usize),
    /// This key, while they have the focus.
    Key(Key),
    /// This was pasted.
    Paste(String),
}

/// How far aside a cell is when `part` of the time it is shaken for is over: from one side to
/// the other and back to the middle.
fn aside(part: f64) -> f64 {
    const PLACES: [f64; 7] = [0.0, 4.0, -4.0, 4.0, -4.0, 4.0, 0.0];
    let at = part.clamp(0.0, 1.0) * (PLACES.len() - 1) as f64;
    let before = (at as usize).min(PLACES.len() - 2);
    let (from, to) = (PLACES[before], PLACES[before + 1]);
    from + (to - from) * (at - before as f64)
}

/// Where the left of the cell `at` is.
fn left(at: usize) -> f64 {
    at as f64 * (CELL.width + GAP)
}

/// How long ago something began to move in a cell, in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Moving {
    digit: f64,
    shake: f64,
}

impl Moving {
    /// Nothing moves any more.
    const OVER: Self = Self {
        digit: DIGIT,
        shake: SHAKE,
    };
}

/// Widget of [`cells`].
pub struct CellsWidget {
    has: Cells,
    theme: Theme,
    moving: Vec<Moving>,
}

impl CellsWidget {
    fn new(has: Cells, theme: Theme) -> Self {
        let moving = vec![Moving::OVER; has.cells.len()];
        Self { has, theme, moving }
    }

    /// Shows `next` from now on; whether something moves in them.
    fn change(&mut self, next: Cells) -> bool {
        self.moving.resize(next.cells.len(), Moving::OVER);
        let before = self.has.cells.iter().copied();
        let before = before.chain(std::iter::repeat(Cell::default()));
        for ((moving, before), next) in self.moving.iter_mut().zip(before).zip(&next.cells) {
            if self.theme.motion.still {
                continue;
            }
            if next.digit.is_some() && next.digit != before.digit {
                moving.digit = 0.0;
            }
            if next.shaken > 0 && next.shaken != before.shaken {
                moving.shake = 0.0;
            }
        }
        self.has = next;
        self.moving.iter().any(|moving| *moving != Moving::OVER)
    }

    fn digits(&self) -> String {
        self.has
            .cells
            .iter()
            .filter_map(|cell| cell.digit)
            .collect()
    }

    fn paint_digit(&self, ctx: &mut PaintCtx<'_>, painter: &mut Painter<'_>, at: usize, x: f64) {
        let Some(digit) = self.has.cells[at].digit else {
            return;
        };
        let part = self.moving[at].digit / DIGIT;
        let face = self.theme.scaled(20.0, 27.0);
        let text = digit.to_string();
        let (fonts, layouts) = ctx.text_contexts();
        let mut builder = layouts.ranged_builder(fonts, &text, 1.0, true);
        builder.push_default(StyleProperty::FontFamily(face.family()));
        builder.push_default(StyleProperty::FontSize(face.size));
        builder.push_default(StyleProperty::FontWeight(face.weight));
        builder.push_default(StyleProperty::Brush(BrushIndex(0)));
        let mut layout = builder.build(&text);
        layout.break_all_lines(None);
        let space = CELL - Size::new(layout.width().into(), layout.height().into());
        // From a little under its place
        let under = CELL.height * 0.2 * (1.0 - part);
        let place = Affine::translate((x + space.width / 2.0, space.height / 2.0 + under));
        let color = self.theme.palette.text_primary;
        let color = color.multiply_alpha(part as f32);
        render_text(painter, place, &layout, &[color.into()], true);
    }
}

impl Widget for CellsWidget {
    type Action = CellsEvent;

    fn accepts_focus(&self) -> bool {
        true
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn property_changed(&mut self, _ctx: &mut UpdateCtx<'_>, _property_type: TypeId) {}

    fn update(&mut self, ctx: &mut UpdateCtx<'_>, _props: &mut PropertiesMut<'_>, event: &Update) {
        match event {
            Update::WidgetAdded if self.has.focus != 0 => {
                ctx.submit_untyped_action(Box::new(FocusRequest(ctx.widget_id())));
            }
            Update::FocusChanged(_) => ctx.request_paint_only(),
            _ => {}
        }
    }

    fn on_anim_frame(
        &mut self,
        ctx: &mut UpdateCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        interval: u64,
    ) {
        let passed = interval as f64 * 1e-9;
        for moving in &mut self.moving {
            moving.digit = (moving.digit + passed).min(DIGIT);
            moving.shake = (moving.shake + passed).min(SHAKE);
        }
        ctx.request_paint_only();
        if self.moving.iter().any(|moving| *moving != Moving::OVER) {
            ctx.request_anim_frame();
        }
    }

    fn on_pointer_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &PointerEvent,
    ) {
        if let PointerEvent::Down(event) = event
            && event
                .button
                .is_none_or(|button| button == PointerButton::Primary)
        {
            let x = ctx.local_position(event.state.position).x;
            let mut every = 0..self.has.cells.len();
            if let Some(at) = every.find(|at| (0.0..CELL.width).contains(&(x - left(*at)))) {
                ctx.submit_action::<CellsEvent>(CellsEvent::Press(at));
            }
            ctx.request_focus();
            ctx.set_handled();
        }
    }

    fn on_text_event(
        &mut self,
        ctx: &mut EventCtx<'_>,
        _props: &mut PropertiesMut<'_>,
        event: &TextEvent,
    ) {
        let event = match event {
            TextEvent::Keyboard(event) => {
                let mods = event.modifiers;
                let for_others = matches!(
                    &event.key,
                    Key::Named(NamedKey::Tab | NamedKey::Escape | NamedKey::Unidentified)
                );
                if !event.state.is_down() || for_others || mods.ctrl() || mods.alt() || mods.meta()
                {
                    return;
                }
                CellsEvent::Key(event.key.clone())
            }
            TextEvent::ClipboardPaste(text) => CellsEvent::Paste(text.clone()),
            _ => return,
        };
        ctx.submit_action::<CellsEvent>(event);
        ctx.set_handled();
    }

    fn measure(
        &mut self,
        _ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        _len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        let count = self.has.cells.len();
        Length::px(match axis {
            Axis::Horizontal => (left(count) - GAP).max(0.0),
            Axis::Vertical => CELL.height,
        })
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, _size: Size) {}

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let palette = self.theme.palette;
        let focused = ctx.is_focus_target();
        for at in 0..self.has.cells.len() {
            let x = left(at) + aside(self.moving[at].shake / SHAKE);
            let place = Rect::from_origin_size((x, 0.0), CELL);
            let line = if self.has.wrong {
                palette.field_error
            } else if focused && self.has.active == at {
                palette.field_cell_active
            } else {
                palette.field_cell_line
            };
            let whole = place.to_rounded_rect(RADIUS);
            painter.fill(whole, palette.field_cell).draw();
            let around = place
                .inset(-LINE / 2.0)
                .to_rounded_rect(RADIUS - LINE / 2.0);
            painter.stroke(around, &Stroke::new(LINE), line).draw();
            self.paint_digit(ctx, painter, at, x);
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::TextInput
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        node.set_label(&*self.has.name);
        node.set_value(self.digits());
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }

    fn get_debug_text(&self) -> Option<String> {
        Some(self.digits())
    }
}

/// View of [`cells`].
struct CellsView<F, State> {
    has: Cells,
    theme: Theme,
    on_event: F,
    phantom: PhantomData<fn() -> State>,
}

/// `has` side by side; `on_event` gets what is done to them.
pub fn cells<F, State>(
    has: Cells,
    theme: Theme,
    on_event: F,
) -> impl WidgetView<State> + use<F, State>
where
    F: Fn(&mut State, CellsEvent) + Send + Sync + 'static,
    State: 'static,
{
    CellsView {
        has,
        theme,
        on_event,
        phantom: PhantomData,
    }
}

impl<F, State: 'static> ViewMarker for CellsView<F, State> {}

impl<F, State> View<State, (), ViewCtx> for CellsView<F, State>
where
    F: Fn(&mut State, CellsEvent) + Send + Sync + 'static,
    State: 'static,
{
    type Element = Pod<CellsWidget>;
    type ViewState = ();

    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, Self::ViewState) {
        let widget = CellsWidget::new(self.has.clone(), self.theme);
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
        if self.theme != prev.theme {
            element.widget.theme = self.theme;
            element.ctx.request_render();
        }
        if self.has != prev.has {
            if self.has.cells.len() != prev.has.cells.len() {
                element.ctx.request_layout();
            }
            if element.widget.change(self.has.clone()) {
                element.ctx.request_anim_frame();
            }
            element.ctx.request_render();
        }
        if self.has.focus != 0 && self.has.focus != prev.has.focus {
            let own = element.ctx.widget_id();
            element
                .ctx
                .submit_untyped_action(Box::new(FocusRequest(own)));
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
        app_state: &mut State,
    ) -> MessageResult<()> {
        match message.take_message::<CellsEvent>() {
            Some(event) => {
                (self.on_event)(app_state, *event);
                MessageResult::Action(())
            }
            None => MessageResult::Stale,
        }
    }
}
