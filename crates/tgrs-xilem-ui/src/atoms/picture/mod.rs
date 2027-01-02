//! A picture behind other things, and one that stands for something.

use std::{any::TypeId, marker::PhantomData, sync::Arc};

use xilem::{
    AnyWidgetView, Color, ImageBrush, Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, View, ViewMarker},
    masonry::{
        accesskit::{Node, Role},
        core::{
            AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NoAction, PaintCtx, PropertiesRef,
            RegisterCtx, UpdateCtx, Widget,
        },
        imaging::{Composite, GroupRef, Painter},
        kurbo::{Affine, Axis, Rect, RoundedRectRadii, Size, Vec2},
        layout::{Dim, LenReq, Length},
        properties::Dimensions,
    },
    peniko::{BlendMode, Compose, Extend, Mix},
    style::Style,
    view::{ObjectFit, image, svg},
};

use super::moving::{Follows, Shown};

#[cfg(test)]
mod tests;

/// How a picture fills a space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// All of the space, cutting off what is too much.
    Cover,
    /// All of the picture is seen.
    Contain,
    /// All of the space, distorted.
    Stretch,
    /// As big as it is, again and again.
    Tile,
    /// As big as it is, in the middle.
    Center,
}

/// Where inside its parent a [`decoration`] sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    /// Upper-left corner.
    TopLeft,
    /// Upper-right corner.
    TopRight,
    /// Lower-left corner.
    BottomLeft,
    /// Lower-right corner.
    BottomRight,
    /// Centered horizontally and vertically.
    Center,
    /// Stretches across the entire parent.
    Fill,
}

/// Computes the painted clip rectangle and image transform for a decoration inside `area`.
pub(crate) fn placed_in(
    picture: Size,
    area: Size,
    anchor: Anchor,
    fit: Fit,
    box_size: Option<[f32; 2]>,
    offset: [f32; 2],
) -> Option<(Rect, Affine)> {
    if picture.is_zero_area() || area.is_zero_area() {
        return None;
    }
    let shift = Vec2::new(f64::from(offset[0]), f64::from(offset[1]));
    let target = match anchor {
        Anchor::Fill => Rect::from_origin_size((shift.x, shift.y), area),
        _ => {
            let dims = match box_size {
                Some([w, h]) => Size::new(f64::from(w), f64::from(h)),
                None => picture,
            };
            let origin = match anchor {
                Anchor::TopLeft => shift,
                Anchor::TopRight => Vec2::new(area.width - dims.width, 0.0) + shift,
                Anchor::BottomLeft => Vec2::new(0.0, area.height - dims.height) + shift,
                Anchor::BottomRight => {
                    Vec2::new(area.width - dims.width, area.height - dims.height) + shift
                }
                Anchor::Center => {
                    Vec2::new(
                        (area.width - dims.width) / 2.0,
                        (area.height - dims.height) / 2.0,
                    ) + shift
                }
                Anchor::Fill => unreachable!(),
            };
            Rect::from_origin_size((origin.x, origin.y), dims)
        }
    };
    let (local_seen, local_tx) = placed(picture, target.size(), fit)?;
    let origin_shift = Vec2::new(target.x0, target.y0);
    let seen = (local_seen + origin_shift).intersect(area.to_rect());
    if seen.is_zero_area() {
        return None;
    }
    let tx = match (anchor, fit, box_size) {
        (Anchor::Fill, Fit::Tile, Some([w, h])) if w > 0.0 && h > 0.0 => {
            Affine::scale_non_uniform(f64::from(w) / picture.width, f64::from(h) / picture.height)
                .then_translate(origin_shift)
        }
        _ => local_tx.then_translate(origin_shift),
    };
    Some((seen, tx))
}

/// What `draw` draws in this `place`, with `color` over it where it isn't transparent.
pub(crate) fn colored(
    painter: &mut Painter<'_>,
    place: Rect,
    color: Color,
    draw: impl FnOnce(&mut Painter<'_>),
) {
    if color == Color::TRANSPARENT {
        return draw(painter);
    }
    let over = BlendMode::new(Mix::Normal, Compose::SrcAtop);
    painter.push_group(GroupRef::new());
    draw(painter);
    let over = Composite::new(over, 1.0);
    painter.fill(place, color).composite(over).draw();
    painter.pop_group();
}

/// The picture of a [`logo`].
#[derive(Debug, Clone)]
pub enum Logo {
    /// An SVG.
    Drawing(Arc<usvg::Tree>),
    /// Any other picture.
    Pixels(ImageBrush),
}

impl Logo {
    /// Reads the SVG `markup`; `None` if it isn't one. Unlike an icon it may have gradients
    /// and pictures.
    pub fn drawing(markup: &str) -> Option<Self> {
        let tree = usvg::Tree::from_str(markup, &usvg::Options::default()).ok()?;
        Some(Self::Drawing(Arc::new(tree)))
    }
}

/// All of `picture` in a square `size` wide.
pub fn logo<State: 'static>(picture: Logo, size: f64) -> Box<AnyWidgetView<State>> {
    let dims = (Length::px(size), Length::px(size));
    match picture {
        Logo::Drawing(tree) => {
            let drawing = svg(tree).decorative(true).fit(ObjectFit::Contain);
            drawing.dims(dims).boxed()
        }
        Logo::Pixels(pixels) => {
            let pixels = image(pixels).decorative(true).fit(ObjectFit::Contain);
            pixels.dims(dims).boxed()
        }
    }
}

/// What part of `area` a picture of size `picture` fills, and how the picture is moved and
/// scaled for it; `None` if there is nothing to see.
pub(crate) fn placed(picture: Size, area: Size, fit: Fit) -> Option<(Rect, Affine)> {
    if picture.is_zero_area() || area.is_zero_area() {
        return None;
    }
    let (wide, high) = (area.width / picture.width, area.height / picture.height);
    let space = area.to_rect();
    let middle = |scale: f64| {
        let size = picture * scale;
        let corner = Vec2::new(area.width - size.width, area.height - size.height) / 2.0;
        let seen = (size.to_rect() + corner).intersect(space);
        (seen, Affine::scale(scale).then_translate(corner))
    };
    Some(match fit {
        Fit::Cover => middle(wide.max(high)),
        Fit::Contain => middle(wide.min(high)),
        Fit::Center => middle(1.0),
        Fit::Stretch => (space, Affine::scale_non_uniform(wide, high)),
        Fit::Tile => (space, Affine::IDENTITY),
    })
}

/// Widget of [`background`], [`photo`] and [`contained_under`].
pub struct BackgroundWidget {
    picture: Shown,
    fit: Fit,
    corners: [f64; 4],
    /// The color over it.
    over: Color,
}

impl Widget for BackgroundWidget {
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
        _axis: Axis,
        _len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        Length::ZERO
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, _size: Size) {}

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let Some(shown) = self.picture.now() else {
            return;
        };
        let image = &shown.image;
        let picture = Size::new(f64::from(image.width), f64::from(image.height));
        if let Some((seen, placed)) = placed(picture, ctx.content_box().size(), self.fit) {
            let [top_left, top_right, bottom_right, bottom_left] = self.corners;
            let radii = RoundedRectRadii::new(top_left, top_right, bottom_right, bottom_left);
            let seen = seen.to_rounded_rect(radii);
            let picture = painter.fill(seen, &shown);
            picture.brush_transform(Some(placed)).draw();
            if self.over != Color::TRANSPARENT {
                painter.fill(seen, self.over).draw();
            }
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
        ChildrenIds::new()
    }
}

/// View of [`background`], [`photo`] and [`contained_under`].
struct Background<State> {
    picture: Shown,
    fit: Fit,
    corners: [f64; 4],
    over: Color,
    phantom: PhantomData<fn() -> State>,
}

/// `picture` in all of the space there is, `opacity` of it seen: the first child of a stack.
pub fn background<State: 'static>(
    picture: ImageBrush,
    fit: Fit,
    opacity: f32,
) -> impl WidgetView<State> + use<State> {
    let picture = match fit {
        Fit::Tile => picture.with_extend(Extend::Repeat),
        _ => picture,
    };
    Background {
        picture: picture.multiply_alpha(opacity).into(),
        fit,
        corners: [0.0; 4],
        over: Color::TRANSPARENT,
        phantom: PhantomData,
    }
    .dims(Dimensions::new(Dim::Stretch, Dim::Stretch))
}

/// `picture` in all of the space there is, cut to that and to the `corners`, from the top left
/// one clockwise.
pub fn photo<State: 'static>(
    picture: ImageBrush,
    corners: [f64; 4],
) -> impl WidgetView<State> + use<State> {
    photo_under(Color::TRANSPARENT, picture.into(), corners)
}

/// The same with the color `over` it.
pub fn photo_under<State: 'static>(
    over: Color,
    picture: Shown,
    corners: [f64; 4],
) -> impl WidgetView<State> + use<State> {
    Background {
        picture,
        fit: Fit::Cover,
        corners,
        over,
        phantom: PhantomData,
    }
    .dims(Dimensions::new(Dim::Stretch, Dim::Stretch))
}

/// All of `picture` in the middle of the space there is, with these `corners` and the color
/// `over` it.
pub fn contained_under<State: 'static>(
    over: Color,
    picture: Shown,
    corners: [f64; 4],
) -> impl WidgetView<State> + use<State> {
    Background {
        picture,
        fit: Fit::Contain,
        corners,
        over,
        phantom: PhantomData,
    }
    .dims(Dimensions::new(Dim::Stretch, Dim::Stretch))
}

impl<State: 'static> ViewMarker for Background<State> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx> for Background<State> {
    type Element = Pod<BackgroundWidget>;
    type ViewState = Follows;

    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, Self::ViewState) {
        let widget = BackgroundWidget {
            picture: self.picture.clone(),
            fit: self.fit,
            corners: self.corners,
            over: self.over,
        };
        let follows = Follows::new(Some(&self.picture), ctx);
        (ctx.create_pod(widget), follows)
    }

    fn rebuild(
        &self,
        prev: &Self,
        follows: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        _: &mut State,
    ) {
        let is_same = self.picture == prev.picture;
        let look = |of: &Self| (of.fit, of.corners, of.over);
        if !is_same {
            *follows = Follows::new(Some(&self.picture), ctx);
        }
        if !is_same || look(self) != look(prev) {
            element.widget.picture = self.picture.clone();
            element.widget.over = self.over;
            (element.widget.fit, element.widget.corners) = (self.fit, self.corners);
            element.ctx.request_render();
        }
    }

    fn teardown(&self, follows: &mut Self::ViewState, _: &mut ViewCtx, _: Mut<'_, Self::Element>) {
        *follows = Follows::default();
    }

    fn message(
        &self,
        _: &mut Self::ViewState,
        message: &mut MessageCtx,
        mut element: Mut<'_, Self::Element>,
        _: &mut State,
    ) -> MessageResult<Action> {
        if Follows::hears(message, &mut element) {
            MessageResult::Nop
        } else {
            MessageResult::Stale
        }
    }
}

/// Click-through widget of [`decoration`].
pub struct DecorationWidget {
    picture: Shown,
    anchor: Anchor,
    fit: Fit,
    size: Option<[f32; 2]>,
    offset: [f32; 2],
    opacity: f32,
}

impl Widget for DecorationWidget {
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
        _axis: Axis,
        _len_req: LenReq,
        _cross_length: Option<Length>,
    ) -> Length {
        Length::ZERO
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, _size: Size) {}

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let Some(mut shown) = self.picture.now() else {
            return;
        };
        if self.fit == Fit::Tile {
            shown = shown.with_extend(Extend::Repeat);
        }
        shown = shown.multiply_alpha(self.opacity);
        let image = &shown.image;
        let picture = Size::new(f64::from(image.width), f64::from(image.height));
        if let Some((seen, tx)) = placed_in(
            picture,
            ctx.content_box().size(),
            self.anchor,
            self.fit,
            self.size,
            self.offset,
        ) {
            painter.fill(seen, &shown).brush_transform(Some(tx)).draw();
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
        ChildrenIds::new()
    }
}

struct Decoration<State> {
    picture: Shown,
    anchor: Anchor,
    fit: Fit,
    size: Option<[f32; 2]>,
    offset: [f32; 2],
    opacity: f32,
    phantom: PhantomData<fn() -> State>,
}

/// Click-through static or animated decoration anchored inside a `zstack`.
pub fn decoration<State: 'static>(
    picture: Shown,
    anchor: Anchor,
    fit: Fit,
    size: Option<[f32; 2]>,
    offset: [f32; 2],
    opacity: f32,
) -> impl WidgetView<State> + use<State> {
    Decoration {
        picture,
        anchor,
        fit,
        size,
        offset,
        opacity,
        phantom: PhantomData,
    }
    .dims(Dimensions::new(Dim::Stretch, Dim::Stretch))
}

impl<State: 'static> ViewMarker for Decoration<State> {}

impl<State: 'static, Action: 'static> View<State, Action, ViewCtx> for Decoration<State> {
    type Element = Pod<DecorationWidget>;
    type ViewState = Follows;

    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, Self::ViewState) {
        let widget = DecorationWidget {
            picture: self.picture.clone(),
            anchor: self.anchor,
            fit: self.fit,
            size: self.size,
            offset: self.offset,
            opacity: self.opacity,
        };
        let follows = Follows::new(Some(&self.picture), ctx);
        (ctx.create_pod(widget), follows)
    }

    fn rebuild(
        &self,
        prev: &Self,
        follows: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        _: &mut State,
    ) {
        let is_same = self.picture == prev.picture;
        let look = |of: &Self| (of.anchor, of.fit, of.size, of.offset, of.opacity);
        if !is_same {
            *follows = Follows::new(Some(&self.picture), ctx);
        }
        if !is_same || look(self) != look(prev) {
            element.widget.picture = self.picture.clone();
            element.widget.anchor = self.anchor;
            element.widget.fit = self.fit;
            element.widget.size = self.size;
            element.widget.offset = self.offset;
            element.widget.opacity = self.opacity;
            element.ctx.request_render();
        }
    }

    fn teardown(&self, follows: &mut Self::ViewState, _: &mut ViewCtx, _: Mut<'_, Self::Element>) {
        *follows = Follows::default();
    }

    fn message(
        &self,
        _: &mut Self::ViewState,
        message: &mut MessageCtx,
        mut element: Mut<'_, Self::Element>,
        _: &mut State,
    ) -> MessageResult<Action> {
        if Follows::hears(message, &mut element) {
            MessageResult::Nop
        } else {
            MessageResult::Stale
        }
    }
}
