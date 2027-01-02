//! A file, a song or a voice message: a circle, and beside it what it is called.

use rune::{Color, El, Live, Pixels, Shape, canvas, col, el, row, text::measure, tok::TextStyle};

use crate::{
    atoms::{
        dot::with_dot,
        label::{line, strong, strong_line},
        message_text::End,
        picture::{cover, selected_over},
        spinner::loaded,
    },
    icons::icon,
    tokens::{Control, NightPalette as P, Size, Typeface, bold},
};

/// How large the smaller circle is, where it is on the other, and how large its icon is.
const BADGE: [f32; 3] = [20.0, 28.0, 14.0];
/// How wide the line is that shows how much is loaded: in the circle, and in the smaller one.
const RINGS: [f32; 2] = [3.0, 2.0];
/// How wide a bar of a waveform is, and the space after it.
const BAR: [f32; 2] = [2.0, 1.0];
/// How much lower than the circle the middle of the bars is.
const BARS_MIDDLE: f32 = 11.0;

/// What is different where a picture is in place of the circle.
#[derive(Clone, Copy, Default)]
struct Difference {
    /// How far it stands out of what else is in the bubble: at the left, and over and under it.
    out: [f32; 2],
    /// More space beside it.
    gap: f32,
    /// How much lower the name begins.
    text_top: f32,
    /// More space under the name.
    line_gap: f32,
}

const PICTURED: Difference = Difference {
    out: [6.0, 2.0],
    gap: 3.0,
    text_top: 1.0,
    line_gap: -2.0,
};
/// The space over what a press does.
const PRESS_GAP: f32 = 6.0;

/// What is beside the circle.
#[derive(Debug, Clone, Copy)]
pub enum Name<'a> {
    /// What the file is called.
    Called(&'a str),
    /// How high the bars of a voice message are.
    Bars(&'a [f32]),
}

/// A file in a message.
pub struct File<'a> {
    /// The SVG in the circle.
    pub icon: &'static str,
    /// The SVG in a smaller circle on that.
    pub badge: Option<&'static str>,
    /// Its picture: in the circle, or in place of it.
    pub picture: Option<&'a Pixels>,
    /// How much of it is there, from 0 to 1, while it is loaded: a ring in the smaller circle
    /// shows it, or in the other if there is none.
    pub loaded: Option<&'a Live<f32>>,
    /// What it is.
    pub name: Name<'a>,
    /// How long and how large it is.
    pub note: &'a str,
    /// It is a voice message that nobody has played: a dot is after that.
    pub is_unheard: bool,
    /// What a press on a document does; its picture is in place of the circle then.
    pub press: Option<&'a str>,
    /// How round the corners of that picture are, from the top left on.
    pub corners: [f32; 4],
    /// It is downloaded: that picture has no circle on it.
    pub here: bool,
    /// The message is the user's own.
    pub outgoing: bool,
    /// The space over it, and under it, to what is there in the bubble.
    pub margins: [Option<f32>; 2],
    /// What its last line ends with.
    pub end: Option<End>,
}

/// The font of a file's name.
fn name_font() -> TextStyle {
    let mut font = bold(Typeface::message());
    font.line_height = font.size * Size::message_line();
    font
}

/// How wide the name of a file can be where a message is `width` wide.
pub fn name_room(width: f32, has_picture: bool) -> f32 {
    let beside = if has_picture {
        Size::file_picture() + Size::file_gap() + PICTURED.gap - PICTURED.out[0]
    } else {
        Size::file_size() + Size::file_gap()
    };
    width - Size::file_indent() - beside
}

/// How wide `name` is.
pub fn name_width(name: &str) -> f32 {
    measure(name, &[], name_font(), None).0
}

/// How many bars a voice message has room for where a message is `width` wide.
pub fn most_bars(width: f32) -> usize {
    let [bar, gap] = BAR;
    ((name_room(width, false) + gap) / (bar + gap)).max(1.0) as usize
}

/// `heights` as bars beside each other.
fn bars(heights: &[f32], outgoing: bool) -> El {
    let [bar, gap] = BAR;
    let color = if outgoing {
        P::file_out_wave()
    } else {
        P::file_in_wave()
    };
    let height = 2.0 * BARS_MIDDLE;
    let mut shape = Shape::new();
    for (at, high) in heights.iter().enumerate() {
        let x = at as f32 * (bar + gap);
        shape = shape.rect([x, BARS_MIDDLE - high / 2.0, bar, *high], color);
    }
    let width = heights.len() as f32 * (bar + gap) - gap;
    canvas(shape).size(width, height)
}

/// A circle of the color `fill`, `size` large with an icon in it, and a ring if something is
/// `loading`: how much of it is there, and how wide the line is.
fn circle(
    size: f32,
    (path, glyph): (&'static str, f32),
    loading: Option<(&Live<f32>, f32)>,
    fill: Color,
) -> El {
    let ring = loading.map(|(part, line)| loaded(size, line, part, P::file_icon()));
    el().size(size, size)
        .shrink_by(0.0)
        .radius(size / 2.0)
        .fill(fill)
        .center()
        .child(icon(path, glyph, P::file_icon()))
        .children(ring)
}

/// What is at the left of `file`.
fn sign(file: &File<'_>) -> El {
    let (size, glyph) = (Size::file_size(), (file.icon, Size::file_icon()));
    let [line, small_line] = RINGS;
    let (in_badge, in_circle) = match (file.badge, file.loaded) {
        (Some(_), part) => (part.map(|part| (part, small_line)), None),
        (None, part) => (None, part.map(|part| (part, line))),
    };
    let shade = circle(size, glyph, in_circle, P::picture_time_bg());
    if let (Some(picture), Some(_)) = (file.picture, file.press) {
        let whole = Size::file_picture();
        let middle = (whole - size) / 2.0;
        let button = (!file.here).then(|| shade.absolute(middle, middle));
        let picture = cover(picture, whole, whole, 0.0).corners(file.corners);
        let picture = picture.children(selected_over(whole, whole, file.corners));
        return picture.shrink_by(0.0).children(button);
    }
    let (fill, bubble) = if file.outgoing {
        (P::file_out(), P::bubble_out())
    } else {
        (P::file_in(), P::bubble_in())
    };
    let sign = match file.picture {
        Some(picture) => {
            let round = size / 2.0;
            let picture = cover(picture, size, size, round).shrink_by(0.0);
            let picture = picture.children(selected_over(size, size, [round; 4]));
            picture.child(shade.absolute(0.0, 0.0))
        }
        None => circle(size, glyph, in_circle, fill),
    };
    let badge = file.badge.map(|path| {
        let [size, at, glyph] = BADGE;
        let ring = Control::bubble(file.outgoing).style().background;
        let badge = circle(size, (path, glyph), in_badge, fill);
        badge.border(1.0, ring.unwrap_or(bubble)).absolute(at, at)
    });
    sign.children(badge)
}

/// `file`, to give a press handler to.
pub fn file(file: File<'_>) -> El {
    let sign = sign(&file);
    let press = file.press.filter(|_| file.picture.is_some());
    let differs = press.map_or_else(Difference::default, |_| PICTURED);
    let color = Control::bubble(file.outgoing).style().foreground;
    let color = color.unwrap_or_else(P::text_primary);
    let (meta, accent, dot) = if file.outgoing {
        (P::meta_out(), P::file_out_press(), P::file_out())
    } else {
        (P::meta_in(), P::file_in_press(), P::file_in())
    };
    let font = name_font();
    let (top, gap) = (Size::file_text_top(), Size::file_line_gap());
    let (top, name, gap) = match file.name {
        Name::Called(name) => {
            let name = strong_line(name, font, color);
            (top + differs.text_top, name, gap + differs.line_gap)
        }
        Name::Bars(heights) => {
            let gap = top + font.line_height + gap - 2.0 * BARS_MIDDLE;
            (0.0, bars(heights, file.outgoing), gap)
        }
    };
    let mut small = Typeface::time();
    small.line_height = small.size * Size::time_line();
    // The time is only beside the lines under the name
    let room = file.end.as_ref().map_or(0.0, |end| end.gap + end.width);
    let press = press.map(|words| strong(words, font, accent).mt(PRESS_GAP).mr(room));
    let note = line(file.note, small, meta);
    let note = with_dot(note, file.is_unheard.then_some(dot));
    let lines = col()
        .grow(1.0)
        .shrink()
        .pt(top)
        .pl(Size::file_gap() + differs.gap)
        .child(name)
        .child(note.mt(gap).mr(room))
        .children(press);
    let [left, beyond] = differs.out;
    let end = file.end.map(|end| {
        let right = Some(0.0);
        end.element.pin(None, None, right, Some(beyond))
    });
    let margin = |space: Option<f32>| {
        let space = space.map_or(0.0, |space| space - Size::part_gap());
        space - beyond
    };
    let [over, under] = file.margins;
    let indent = Size::file_indent() - left;
    row()
        .min_w(Size::file_min_width() - indent)
        .ml(indent)
        .mt(margin(over))
        .mb(margin(under))
        .child(sign)
        .child(lines)
        .children(end)
}

#[cfg(test)]
mod tests;
