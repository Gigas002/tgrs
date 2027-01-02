//! Pictures and videos from one edge of a bubble to the other, with the time on them.

use rune::{Color, El, Live, Pixels, el};

use crate::{
    atoms::{
        label::text,
        message_time::on_picture,
        picture::{contain, cover, selected_over},
        spinner::loaded,
    },
    icons::icon,
    tokens::{NightPalette as P, Size, Typeface},
};

/// How large the button on a picture is, and the icon on it.
const BUTTON: [f32; 2] = [44.0, 24.0];
/// How wide the line is that shows how much is loaded.
const RING: f32 = 3.0;
/// How much darker what is behind a picture is.
const SHADE: f32 = 48.0 / 255.0;

/// A picture.
pub struct Photo<'a> {
    /// It; `None` while there is nothing to show of it.
    pub pixels: Option<&'a Pixels>,
    /// What is seen behind it if it doesn't cover its place: a small one, for it to look
    /// blurred.
    pub behind: Option<&'a Pixels>,
    /// How large its place is.
    pub size: (f32, f32),
    /// How round its corners are, from the top left on.
    pub corners: [f32; 4],
    /// Parts of it can be transparent: the color of a selected message is only over the others.
    pub is_sticker: bool,
    /// The button on it, if it has one.
    pub button: Option<Button<'a>>,
    /// How long that is.
    pub length: Option<&'a str>,
    /// The time of the message.
    pub time: Option<El>,
}

/// A button on a picture, which is pressed with it: it plays a video, or stops to load it.
#[derive(Debug, Clone, Copy)]
pub struct Button<'a> {
    /// Its SVG.
    pub icon: &'static str,
    /// How much of the picture is there, from 0 to 1, while it is loaded.
    pub loaded: Option<&'a Live<f32>>,
}

impl Button<'_> {
    /// It in the middle of a picture that is as large as `picture`.
    pub fn on(self, picture: (f32, f32)) -> El {
        let [size, glyph] = BUTTON;
        let middle = |whole: f32| (whole - size) / 2.0;
        let color = P::picture_time();
        let ring = self.loaded.map(|part| loaded(size, RING, part, color));
        el().size(size, size)
            .radius(size / 2.0)
            .fill(P::picture_time_bg())
            .center()
            .child(icon(self.icon, glyph, color))
            .children(ring)
            .absolute(middle(picture.0), middle(picture.1))
    }
}

/// `photo` with what is written on it.
pub fn photo(photo: Photo<'_>) -> El {
    let (width, height) = photo.size;
    let place = el().size(width, height).shrink_by(0.0);
    let place = match (photo.pixels, photo.behind) {
        (None, _) => place.fill(P::surface_elevated()).corners(photo.corners),
        (Some(pixels), None) => {
            place.child(cover(pixels, width, height, 0.0).corners(photo.corners))
        }
        (Some(pixels), Some(behind)) => {
            let shade = el().size(width, height).fill(Color::BLACK.alpha(SHADE));
            let layers = [
                cover(behind, width, height, 0.0),
                shade.absolute(0.0, 0.0),
                contain(pixels, width, height, 0.0).absolute(0.0, 0.0),
            ];
            let layers = el().size(width, height).children(layers);
            place.child(layers.clip_corners(photo.corners))
        }
    };
    let over = match photo.pixels.filter(|_| photo.is_sticker) {
        Some(pixels) => P::is_selected().then(|| {
            let same = cover(pixels, width, height, 0.0).corners(photo.corners);
            let colored = same.pixels_tint(P::selected_sticker());
            colored.absolute(0.0, 0.0).key("selected-sticker")
        }),
        None => selected_over(width, height, photo.corners),
    };
    let place = place.children(over);
    let margin = Some(Size::picture_time_margin());
    let button = photo.button.map(|button| button.on(photo.size));
    let length = photo.length.map(|length| {
        let mut font = Typeface::time();
        font.line_height = font.size * Size::time_line();
        let length = el().center().child(text(length, font, P::picture_time()));
        on_picture(length).pin(margin, margin, None, None)
    });
    let time = photo.time.map(|time| time.pin(None, None, margin, margin));
    place.children(button).children(length).children(time)
}
