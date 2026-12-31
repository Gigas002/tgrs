//! Pictures and videos from one edge of a bubble to the other, with the time on them.

use rune::{Color, El, Pixels, el};

use crate::{
    atoms::{
        label::text,
        message_time::on_picture,
        picture::{contain, cover, selected_over},
    },
    icons::icon,
    tokens::{NightPalette as P, Size, Typeface},
};

/// How large the button that plays a video is, and the icon on it.
const PLAY: [f32; 2] = [44.0, 24.0];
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
    /// The SVG of the button on it, if it is a video.
    pub play: Option<&'static str>,
    /// How long that is.
    pub length: Option<&'a str>,
    /// The time of the message.
    pub time: Option<El>,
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
    let place = place.children(selected_over(width, height, photo.corners));
    let margin = Some(Size::picture_time_margin());
    let play = photo.play.map(|path| {
        let [size, glyph] = PLAY;
        let middle = |whole: f32| (whole - size) / 2.0;
        el().size(size, size)
            .radius(size / 2.0)
            .fill(P::picture_time_bg())
            .center()
            .child(icon(path, glyph, P::picture_time()))
            .absolute(middle(width), middle(height))
    });
    let length = photo.length.map(|length| {
        let mut font = Typeface::time();
        font.line_height = font.size * Size::time_line();
        let length = el().center().child(text(length, font, P::picture_time()));
        on_picture(length).pin(margin, margin, None, None)
    });
    let time = photo.time.map(|time| time.pin(None, None, margin, margin));
    place.children(play).children(length).children(time)
}
