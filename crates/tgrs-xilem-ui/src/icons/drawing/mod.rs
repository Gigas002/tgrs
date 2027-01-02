//! SVGs as lines and areas: sharp at every size and on every screen, where Masonry's own
//! SVG is a picture with one pixel for each logical one.

use std::{any::TypeId, marker::PhantomData, sync::Arc};

use usvg::tiny_skia_path::PathSegment;
use xilem::{
    Color, Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, View, ViewMarker},
    masonry::{
        accesskit::{Node, Role},
        core::{
            AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NoAction, PaintCtx, PropertiesRef,
            RegisterCtx, UpdateCtx, Widget,
        },
        imaging::Painter,
        kurbo::{Affine, Axis, BezPath, Cap, Join, Point, Size, Stroke, Vec2},
        layout::{LenReq, Length},
        peniko::Fill,
    },
    style::Style,
};

/// What an SVG of flat colors draws. Its gradients, pictures and masks are left out.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Drawing {
    size: Size,
    shapes: Vec<Shape>,
    /// Some of them are only seen in part.
    clipped: bool,
}

/// A line or an area of a [`Drawing`].
#[derive(Debug, Clone, PartialEq)]
struct Shape {
    path: BezPath,
    place: Affine,
    brush: Brush,
    color: Color,
}

/// How a [`Shape`]'s path is drawn.
#[derive(Debug, Clone, PartialEq)]
enum Brush {
    Area(Fill),
    Line(Stroke),
}

impl Drawing {
    /// Reads the SVG `markup`; `None` if it isn't one.
    pub fn parse(markup: &str) -> Option<Self> {
        let tree = usvg::Tree::from_str(markup, &usvg::Options::default()).ok()?;
        let size = tree.size();
        let mut shapes = Vec::new();
        add_group(tree.root(), 1.0, &mut shapes);
        let seen = tree.root().abs_stroke_bounding_box();
        let clipped = seen.left() < 0.0
            || seen.top() < 0.0
            || seen.right() > size.width()
            || seen.bottom() > size.height();
        Some(Self {
            size: Size::new(size.width().into(), size.height().into()),
            shapes,
            clipped,
        })
    }

    /// Only this `part` of it is seen, from 0 to 1.
    pub(crate) fn faded(mut self, part: f32) -> Self {
        for shape in &mut self.shapes {
            shape.color = shape.color.multiply_alpha(part);
        }
        self
    }

    /// Its own width and height.
    pub fn size(&self) -> Size {
        self.size
    }

    /// How many lines and areas it has.
    pub fn shapes(&self) -> usize {
        self.shapes.len()
    }
}

/// Adds everything in `group`, of which `opacity` is seen, to `shapes`.
fn add_group(group: &usvg::Group, opacity: f32, shapes: &mut Vec<Shape>) {
    let opacity = opacity * group.opacity().get();
    for node in group.children() {
        match node {
            usvg::Node::Group(group) => add_group(group, opacity, shapes),
            usvg::Node::Path(path) if path.is_visible() => add_path(path, opacity, shapes),
            _ => {}
        }
    }
}

/// Adds the area and the line of `path` to `shapes`.
fn add_path(path: &usvg::Path, opacity: f32, shapes: &mut Vec<Shape>) {
    let mut add = |paint: &usvg::Paint, own: usvg::Opacity, brush| {
        if let usvg::Paint::Color(c) = paint {
            let t = path.abs_transform();
            let place = [t.sx, t.ky, t.kx, t.sy, t.tx, t.ty].map(f64::from);
            shapes.push(Shape {
                path: bezier(path.data()),
                place: Affine::new(place),
                brush,
                color: Color::from_rgb8(c.red, c.green, c.blue).with_alpha(opacity * own.get()),
            });
        }
    };
    if let Some(fill) = path.fill() {
        let rule = match fill.rule() {
            usvg::FillRule::NonZero => Fill::NonZero,
            usvg::FillRule::EvenOdd => Fill::EvenOdd,
        };
        add(fill.paint(), fill.opacity(), Brush::Area(rule));
    }
    if let Some(stroke) = path.stroke() {
        add(stroke.paint(), stroke.opacity(), Brush::Line(line(stroke)));
    }
}

fn line(stroke: &usvg::Stroke) -> Stroke {
    let cap = match stroke.linecap() {
        usvg::LineCap::Butt => Cap::Butt,
        usvg::LineCap::Round => Cap::Round,
        usvg::LineCap::Square => Cap::Square,
    };
    let join = match stroke.linejoin() {
        usvg::LineJoin::Round => Join::Round,
        usvg::LineJoin::Bevel => Join::Bevel,
        usvg::LineJoin::Miter | usvg::LineJoin::MiterClip => Join::Miter,
    };
    let dashes = stroke.dasharray().unwrap_or_default();
    Stroke::new(stroke.width().get().into())
        .with_caps(cap)
        .with_join(join)
        .with_miter_limit(stroke.miterlimit().get().into())
        .with_dashes(
            stroke.dashoffset().into(),
            dashes.iter().map(|d| f64::from(*d)),
        )
}

fn bezier(path: &usvg::tiny_skia_path::Path) -> BezPath {
    let at = |p: usvg::tiny_skia_path::Point| Point::new(p.x.into(), p.y.into());
    let mut out = BezPath::new();
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(p) => out.move_to(at(p)),
            PathSegment::LineTo(p) => out.line_to(at(p)),
            PathSegment::QuadTo(a, p) => out.quad_to(at(a), at(p)),
            PathSegment::CubicTo(a, b, p) => out.curve_to(at(a), at(b), at(p)),
            PathSegment::Close => out.close_path(),
        }
    }
    out
}

/// Widget of [`drawing`].
pub struct DrawingWidget {
    drawing: Arc<Drawing>,
    name: Option<Arc<str>>,
}

impl DrawingWidget {
    /// One that says nothing to a screen reader.
    pub(crate) const fn new(drawing: Arc<Drawing>) -> Self {
        Self {
            drawing,
            name: None,
        }
    }

    /// What it shows.
    pub fn drawing(&self) -> &Drawing {
        &self.drawing
    }
}

impl Widget for DrawingWidget {
    type Action = NoAction;

    fn accepts_pointer_interaction(&self) -> bool {
        false
    }

    fn register_children(&mut self, _ctx: &mut RegisterCtx<'_>) {}

    fn property_changed(&mut self, _ctx: &mut UpdateCtx<'_>, _property_type: TypeId) {}

    fn measure(
        &mut self,
        _ctx: &mut MeasureCtx<'_>,
        _props: &PropertiesRef<'_>,
        axis: Axis,
        _len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        Length::px(self.drawing.size.get_coord(axis))
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, _size: Size) {}

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let (own, area) = (self.drawing.size, ctx.content_box().size());
        if own.is_zero_area() || area.is_zero_area() {
            return;
        }
        let scale = (area.width / own.width).min(area.height / own.height);
        let corner = Vec2::new(area.width, area.height) - own.to_vec2() * scale;
        let whole = Affine::scale(scale).then_translate(corner / 2.0);
        if self.drawing.clipped {
            painter.push_fill_clip(whole.transform_rect_bbox(own.to_rect()));
        }
        for shape in &self.drawing.shapes {
            let place = whole * shape.place;
            match &shape.brush {
                Brush::Area(rule) => {
                    let area = painter.fill(&shape.path, shape.color);
                    area.transform(place).fill_rule(*rule).draw();
                }
                Brush::Line(line) => {
                    let line = painter.stroke(&shape.path, line, shape.color);
                    line.transform(place).draw();
                }
            }
        }
        if self.drawing.clipped {
            painter.pop_clip();
        }
    }

    fn accessibility_role(&self) -> Role {
        Role::Image
    }

    fn accessibility(
        &mut self,
        _ctx: &mut AccessCtx<'_>,
        _props: &PropertiesRef<'_>,
        node: &mut Node,
    ) {
        match &self.name {
            Some(name) => node.set_description(&**name),
            None => node.set_hidden(),
        }
    }

    fn children_ids(&self) -> ChildrenIds {
        ChildrenIds::new()
    }
}

/// View of [`drawing`].
struct DrawingView<State> {
    drawing: Arc<Drawing>,
    name: Option<Arc<str>>,
    phantom: PhantomData<fn() -> State>,
}

/// All of `drawing`, as large as fits in `size`, in its middle. Screen readers say its
/// `name`, and nothing of one without.
pub fn drawing<State: 'static>(
    drawing: Arc<Drawing>,
    name: Option<&str>,
    size: Size,
) -> impl WidgetView<State> + use<State> {
    DrawingView {
        drawing,
        name: name.map(Arc::from),
        phantom: PhantomData,
    }
    .dims((Length::px(size.width), Length::px(size.height)))
}

impl<State: 'static> ViewMarker for DrawingView<State> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx> for DrawingView<State> {
    type Element = Pod<DrawingWidget>;
    type ViewState = ();

    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, Self::ViewState) {
        let widget = DrawingWidget {
            drawing: Arc::clone(&self.drawing),
            name: self.name.clone(),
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
        if !Arc::ptr_eq(&self.drawing, &prev.drawing) && self.drawing != prev.drawing {
            element.widget.drawing = Arc::clone(&self.drawing);
            element.ctx.request_render();
        }
        if self.name != prev.name {
            element.widget.name = self.name.clone();
            element.ctx.request_accessibility_update();
        }
    }

    fn teardown(&self, (): &mut Self::ViewState, _: &mut ViewCtx, _: Mut<'_, Self::Element>) {}

    fn message(
        &self,
        (): &mut Self::ViewState,
        _: &mut MessageCtx,
        _: Mut<'_, Self::Element>,
        _: &mut State,
    ) -> MessageResult<Action> {
        MessageResult::Stale
    }
}

#[cfg(test)]
mod tests;
