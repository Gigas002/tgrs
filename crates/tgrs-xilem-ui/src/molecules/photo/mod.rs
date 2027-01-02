//! Pictures and videos from one edge of a bubble to the other, with the time on them.

use std::{any::TypeId, marker::PhantomData};

use xilem::{
    AnyWidgetView, Color, ImageBrush, Pod, ViewCtx, WidgetView,
    core::{MessageCtx, MessageResult, Mut, View, ViewMarker},
    masonry::{
        accesskit::{Node, Role},
        core::{
            AccessCtx, ChildrenIds, LayoutCtx, MeasureCtx, NoAction, PaintCtx, PropertiesRef,
            RegisterCtx, UpdateCtx, Widget,
        },
        imaging::Painter,
        kurbo::{Axis, RoundedRectRadii, Size},
        layout::{Dim, LenReq, Length, UnitPoint},
        properties::Padding,
    },
    style::Style,
    view::{ZStackExt, sized_box, zstack},
};

use crate::{
    atoms::{
        message_time::length_on_picture,
        moving::{Follows, Shown},
        picture::{Fit, colored, placed},
        spinner::loaded,
    },
    icons::svg_icon,
    tokens::Theme,
};

#[cfg(test)]
mod tests;

/// How large the button on a picture is, and the icon on it.
const BUTTON: [f64; 2] = [44.0, 24.0];
/// How wide the line is that shows how much is loaded.
const RING: f64 = 3.0;
/// How much darker what is behind a picture is.
const SHADE: Color = Color::from_rgba8(0, 0, 0, 48);

/// Where a picture is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    /// How large that is.
    pub size: Size,
    /// It covers all of that. Otherwise all of the picture is seen, with something behind it.
    pub covers: bool,
}

/// What says where a picture is drawn: what else is in its bubble is only measured when all of
/// that is laid out.
pub trait Fits: PartialEq + Clone + Send + Sync + 'static {
    /// Where it is if it has to be at least this wide.
    fn spot(&self, least: f64) -> Spot;
}

/// It is known before.
impl Fits for Spot {
    fn spot(&self, _least: f64) -> Spot {
        *self
    }
}

/// A picture.
pub struct Photo<State: 'static, F> {
    /// It; `None` while there is nothing to show of it.
    pub picture: Option<Shown>,
    /// Behind it where it doesn't cover its place: a small one, for it to look blurred.
    pub behind: Option<ImageBrush>,
    /// Where it is.
    pub fits: F,
    /// How round its corners are, from the top left on.
    pub corners: [f64; 4],
    /// Parts of it can be transparent: the color of a selected message is only over the others.
    pub is_sticker: bool,
    /// The button on it, if it has one.
    pub button: Option<Button>,
    /// How long that is.
    pub length: Option<String>,
    /// The time of the message.
    pub time: Option<Box<AnyWidgetView<State>>>,
}

/// A button on a picture, which is pressed with it: it plays a video, or stops to load it.
#[derive(Debug, Clone, Copy)]
pub struct Button {
    /// Its SVG.
    pub icon: &'static str,
    /// How much of the picture is there, from 0 to 1, while it is loaded.
    pub loaded: Option<f32>,
}

impl Button {
    /// It, to be put in the middle of a picture.
    pub fn view<State: 'static>(self, theme: Theme) -> impl WidgetView<State> + use<State> {
        let [size, glyph] = BUTTON;
        let color = theme.palette.picture_time;
        let motion = theme.motion;
        let ring = self
            .loaded
            .map(|part| loaded(size, RING, part, color, motion));
        zstack((svg_icon(self.icon, color, glyph), ring))
            .alignment(UnitPoint::CENTER)
            .background_color(theme.palette.picture_time_bg)
            .corner_radius(Length::px(size / 2.0))
            .dims((Length::px(size), Length::px(size)))
    }
}

/// `photo` with what is written on it.
pub fn photo<State: 'static, F: Fits>(
    photo: Photo<State, F>,
    theme: Theme,
) -> impl WidgetView<State> + use<State, F> {
    let palette = theme.palette;
    let margin = Length::px(theme.spacing.picture_time_margin);
    let on_it = |view, at: UnitPoint| sized_box(view).padding(Padding::all(margin)).alignment(at);
    let button = photo.button;
    let button = button.map(|button| button.view(theme).alignment(UnitPoint::CENTER));
    let length = photo.length.as_deref();
    let length = length.map(|length| length_on_picture(length, theme).boxed());
    let shown = Picture {
        picture: photo.picture,
        behind: photo.behind,
        fits: photo.fits,
        corners: photo.corners,
        empty: palette.surface_elevated,
        over: if photo.is_sticker {
            theme.over_stickers()
        } else {
            theme.over_pictures()
        },
        is_sticker: photo.is_sticker,
        phantom: PhantomData,
    };
    zstack((
        shown.dims((Dim::Stretch, Dim::Stretch)),
        button,
        length.map(|length| on_it(length, UnitPoint::TOP_LEFT)),
        photo.time.map(|time| on_it(time, UnitPoint::BOTTOM_RIGHT)),
    ))
}

/// How far all of a `picture` is from the edges of its `place`, where that is the most.
fn inset(place: Size, picture: Size) -> f64 {
    let scale = (place.width / picture.width).min(place.height / picture.height);
    let left = place - picture * scale;
    left.width.max(left.height) / 2.0
}

/// Widget of [`photo`]'s picture.
pub struct PhotoWidget<F> {
    picture: Option<Shown>,
    behind: Option<ImageBrush>,
    fits: F,
    corners: [f64; 4],
    /// The color of its place where there is nothing.
    empty: Color,
    /// The color over it.
    over: Color,
    /// That is only where the picture is.
    is_sticker: bool,
}

fn draw(painter: &mut Painter<'_>, picture: &ImageBrush, place: Size, fit: Fit, corners: [f64; 4]) {
    let Some((seen, moved)) = placed(size_of(picture), place, fit) else {
        return;
    };
    painter
        .fill(seen.to_rounded_rect(radii(corners)), picture)
        .brush_transform(Some(moved))
        .draw();
}

fn size_of(picture: &ImageBrush) -> Size {
    let image = &picture.image;
    Size::new(f64::from(image.width), f64::from(image.height))
}

fn radii([top_left, top_right, bottom_right, bottom_left]: [f64; 4]) -> RoundedRectRadii {
    RoundedRectRadii::new(top_left, top_right, bottom_right, bottom_left)
}

impl<F: Fits> PhotoWidget<F> {
    /// It, and what is behind it, in all of its `place`.
    fn draw(&self, place: Size, painter: &mut Painter<'_>) {
        let covers = self.fits.spot(place.width).covers;
        let picture = self.picture.as_ref().and_then(Shown::now);
        if let (true, Some(picture)) = (covers, &picture) {
            return draw(painter, picture, place, Fit::Cover, self.corners);
        }
        let whole = place.to_rounded_rect(radii(self.corners));
        painter.fill(whole, self.empty).draw();
        let Some(picture) = &picture else {
            return;
        };
        if let Some(behind) = &self.behind {
            draw(painter, behind, place, Fit::Cover, self.corners);
        }
        painter.fill(whole, SHADE).draw();
        // It has a part of the corners of its place if it is near enough to them
        let inset = inset(place, size_of(picture));
        let corners = self.corners.map(|corner| (corner - inset).max(0.0));
        draw(painter, picture, place, Fit::Contain, corners);
    }
}

impl<F: Fits> Widget for PhotoWidget<F> {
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
        len_req: LenReq,
        cross_length: Option<Length>,
    ) -> Length {
        let wide = cross_length.filter(|_| axis == Axis::Vertical);
        let size = self.fits.spot(wide.map_or(0.0, Length::get)).size;
        match (axis, len_req) {
            (Axis::Vertical, _) => Length::px(size.height),
            (_, LenReq::FitContent(space)) => Length::px(size.width).min(space),
            _ => Length::px(size.width),
        }
    }

    fn layout(&mut self, _ctx: &mut LayoutCtx<'_>, _props: &PropertiesRef<'_>, _size: Size) {}

    fn paint(
        &mut self,
        ctx: &mut PaintCtx<'_>,
        _props: &PropertiesRef<'_>,
        painter: &mut Painter<'_>,
    ) {
        let place = ctx.content_box().size();
        if self.is_sticker {
            return colored(painter, place.to_rect(), self.over, |painter| {
                self.draw(place, painter);
            });
        }
        self.draw(place, painter);
        if self.over != Color::TRANSPARENT {
            let whole = place.to_rounded_rect(radii(self.corners));
            painter.fill(whole, self.over).draw();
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

struct Picture<State, F> {
    picture: Option<Shown>,
    behind: Option<ImageBrush>,
    fits: F,
    corners: [f64; 4],
    empty: Color,
    over: Color,
    is_sticker: bool,
    phantom: PhantomData<fn() -> State>,
}

impl<State: 'static, F: Fits> Picture<State, F> {
    fn widget(&self) -> PhotoWidget<F> {
        PhotoWidget {
            picture: self.picture.clone(),
            behind: self.behind.clone(),
            fits: self.fits.clone(),
            corners: self.corners,
            empty: self.empty,
            over: self.over,
            is_sticker: self.is_sticker,
        }
    }
}

impl<State: 'static, F: Fits> ViewMarker for Picture<State, F> {}

impl<State: 'static, F: Fits> View<State, (), ViewCtx> for Picture<State, F> {
    type Element = Pod<PhotoWidget<F>>;
    type ViewState = Follows;

    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, Self::ViewState) {
        let follows = Follows::new(self.picture.as_ref(), ctx);
        (ctx.create_pod(self.widget()), follows)
    }

    fn rebuild(
        &self,
        prev: &Self,
        follows: &mut Self::ViewState,
        ctx: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        _: &mut State,
    ) {
        if self.picture != prev.picture {
            *follows = Follows::new(self.picture.as_ref(), ctx);
        }
        if self.fits != prev.fits {
            element.ctx.request_layout();
        } else if (&self.picture, &self.behind) == (&prev.picture, &prev.behind)
            && (self.corners, self.empty, self.over) == (prev.corners, prev.empty, prev.over)
            && self.is_sticker == prev.is_sticker
        {
            return;
        }
        *element.widget = self.widget();
        element.ctx.request_render();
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
    ) -> MessageResult<()> {
        if Follows::hears(message, &mut element) {
            MessageResult::Nop
        } else {
            MessageResult::Stale
        }
    }
}
