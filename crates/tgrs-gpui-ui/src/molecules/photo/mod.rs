//! Pictures and videos from one edge of a bubble to the other, with the time on them.

use gpui::{Div, Img, ObjectFit, Pixels, SharedString, div, prelude::*, px};

use super::bubble::cornered;
use crate::{
    atoms::{
        button::icon,
        message_time::length_on_picture,
        picture::{over, selected_over},
        spinner::loaded,
    },
    tokens::{NightPalette as P, Size},
};

#[cfg(test)]
mod tests;

/// How large the button on a picture is, and the icon on it.
const BUTTON: [Pixels; 2] = [px(44.0), px(24.0)];
/// How wide the line is that shows how much is loaded.
const RING: f32 = 3.0;
/// How much darker what is behind a picture is.
const SHADE: u32 = 48;

/// A picture.
pub struct Photo {
    /// It; `None` while there is nothing to show of it.
    pub picture: Option<Img>,
    /// It doesn't cover its place. Then this is seen behind it: a small one, for it to look
    /// blurred, or `None` if there is none.
    pub behind: Option<Option<Img>>,
    /// How large its place is.
    pub size: [Pixels; 2],
    /// Its own width and height, 0 if they aren't known.
    pub pixels: (i32, i32),
    /// How round its corners are, from the top left on.
    pub corners: [Pixels; 4],
    /// Parts of it can be transparent: in a selected message it has the color itself.
    pub is_sticker: bool,
    /// The button on it, if it has one.
    pub button: Option<Button>,
    /// How long that is.
    pub length: Option<SharedString>,
    /// The time of the message.
    pub time: Option<Div>,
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
    /// It in the middle of a picture that is as large as `picture`.
    pub fn on(self, [width, height]: [Pixels; 2]) -> Div {
        let [size, glyph] = BUTTON;
        let color = P::picture_time();
        let ring = self
            .loaded
            .map(|part| loaded(size.into(), RING, part, color));
        div()
            .absolute()
            .left((width - size) / 2.0)
            .top((height - size) / 2.0)
            .size(size)
            .rounded_full()
            .bg(P::picture_time_bg())
            .flex()
            .items_center()
            .justify_center()
            .child(icon(self.icon, glyph.into(), color))
            .children(ring)
    }
}

/// How far all of a picture `pixels` large is from the edges of its place, where that is the most.
fn inset([width, height]: [Pixels; 2], pixels: (i32, i32)) -> Pixels {
    let (wide, high) = (pixels.0.max(1) as f32, pixels.1.max(1) as f32);
    let scale = (width / wide).min(height / high);
    (width - scale * wide).max(height - scale * high) / 2.0
}

/// `photo` with what is written on it.
pub fn photo(photo: Photo) -> Div {
    let [width, height] = photo.size;
    let place = div().relative().w(width).h(height).flex_shrink_0();
    let round = |picture: Img| cornered(over(picture), photo.corners);
    let shown = match (photo.picture, photo.behind) {
        (None, _) => cornered(place, photo.corners).bg(P::surface_elevated()),
        (Some(picture), None) => place.child(round(picture).object_fit(ObjectFit::Cover)),
        (Some(picture), Some(behind)) => {
            let shade = cornered(div().absolute().size_full(), photo.corners);
            // It has a part of the corners of its place if it is near enough to them
            let inset = inset(photo.size, photo.pixels);
            let corners = photo.corners.map(|corner| (corner - inset).max(px(0.0)));
            let picture = cornered(over(picture), corners);
            cornered(place, photo.corners)
                .bg(P::surface_elevated())
                .children(behind.map(|small| round(small).object_fit(ObjectFit::Cover)))
                .child(shade.bg(gpui::rgba(SHADE)))
                .child(picture.object_fit(ObjectFit::Contain))
        }
    };
    let margin = Size::picture_time_margin();
    let button = photo.button.map(|button| button.on(photo.size));
    let length = photo.length.map(length_on_picture);
    let over = (!photo.is_sticker).then(|| selected_over(photo.corners));
    shown
        .children(over.flatten())
        .children(button)
        .children(length.map(|length| length.absolute().left(margin).top(margin)))
        .children(
            photo
                .time
                .map(|time| time.absolute().right(margin).bottom(margin)),
        )
}
