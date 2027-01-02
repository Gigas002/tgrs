//! A file, a song or a voice message: a circle, and beside it what it is called.

use gpui::{
    Bounds, Canvas, Div, Img, ObjectFit, Pixels, Rgba, SharedString, canvas, div, fill, point,
    prelude::*, px, size,
};

use super::bubble::cornered;
use crate::{
    atoms::{
        button::icon,
        dot::with_dot,
        label::{line, text},
        picture::{cover, over, selected_over},
        selectable_text::End,
        spinner::loaded,
    },
    tokens::{Control, Face, NightPalette as P, Size, Typeface},
};

#[cfg(test)]
mod tests;

/// How large the smaller circle is, where it is on the other, and how large its icon is.
const BADGE: [Pixels; 3] = [px(20.0), px(28.0), px(14.0)];
/// How wide the line is that shows how much is loaded: in the circle, and in the smaller one.
const RINGS: [f32; 2] = [3.0, 2.0];
/// How wide a bar of a waveform is, and the space after it.
const BAR: [f32; 2] = [2.0, 1.0];
/// How much lower than the circle the middle of the bars is.
const BARS_MIDDLE: f32 = 11.0;

/// What is different where a picture is in place of the circle.
#[derive(Clone, Copy)]
struct Difference {
    /// How far it stands out of what else is in the bubble: at the left, and over and under it.
    out: [Pixels; 2],
    /// More space beside it.
    gap: Pixels,
    /// How much lower the name begins.
    text_top: Pixels,
    /// More space under the name.
    line_gap: Pixels,
}

const NONE: Difference = Difference {
    out: [px(0.0); 2],
    gap: px(0.0),
    text_top: px(0.0),
    line_gap: px(0.0),
};
const PICTURED: Difference = Difference {
    out: [px(6.0), px(2.0)],
    gap: px(3.0),
    text_top: px(1.0),
    line_gap: px(-2.0),
};
/// The space over what a press does.
const PRESS_GAP: Pixels = px(6.0);

/// What is beside the circle.
#[derive(Debug, Clone)]
pub enum Name {
    /// What the file is called.
    Called(SharedString),
    /// How high the bars of a voice message are.
    Bars(Vec<f32>),
}

/// A file in a message.
pub struct File {
    /// The SVG in the circle.
    pub icon: &'static str,
    /// The SVG in a smaller circle on that.
    pub badge: Option<&'static str>,
    /// Its picture: in the circle, or in place of it.
    pub picture: Option<Img>,
    /// How much of it is there, from 0 to 1, while it is loaded: a ring in the smaller circle
    /// shows it, or in the other if there is none.
    pub loaded: Option<f32>,
    /// What it is.
    pub name: Name,
    /// How long and how large it is.
    pub note: SharedString,
    /// It is a voice message that nobody has played: a dot is after that.
    pub is_unheard: bool,
    /// What a press on a document does; its picture is in place of the circle then.
    pub press: Option<SharedString>,
    /// How round the corners of that picture are, from the top left on.
    pub corners: [Pixels; 4],
    /// It is downloaded: that picture has no circle on it.
    pub here: bool,
    /// The message is the user's own.
    pub outgoing: bool,
    /// The space over it, and under it, to what is there in the bubble.
    pub margins: [Option<Pixels>; 2],
    /// What its last line ends with, and how wide that is.
    pub end: Option<(End, Pixels)>,
}

/// The font of a file's name.
fn name_face() -> Face {
    let face = Typeface::message();
    Face {
        line_height: Some(face.size * f32::from(Size::message_line())),
        ..face
    }
    .bold()
}

/// How many bars a voice message has room for where a message is `width` wide.
pub fn most_bars(width: Pixels) -> usize {
    let [bar, gap] = BAR;
    let room = width - Size::file_indent() - Size::file_size() - Size::file_gap();
    ((f32::from(room) + gap) / (bar + gap)).max(1.0) as usize
}

/// `heights` as bars beside each other.
fn bars(heights: Vec<f32>, outgoing: bool) -> impl IntoElement {
    let [bar, gap] = BAR;
    let color = if outgoing {
        P::file_out_wave()
    } else {
        P::file_in_wave()
    };
    let width = heights.len() as f32 * (bar + gap) - gap;
    let drawn: Canvas<()> = canvas(
        |_, _, _| {},
        move |area, (), window, _| {
            for (at, height) in heights.iter().enumerate() {
                let corner = point(px(at as f32 * (bar + gap)), px(BARS_MIDDLE - height / 2.0));
                let bar = Bounds::new(area.origin + corner, size(px(bar), px(*height)));
                window.paint_quad(fill(bar, color));
            }
        },
    );
    drawn.w(px(width)).h(px(2.0 * BARS_MIDDLE))
}

/// A circle of the color `behind`, `size` large with an icon in it, and a ring if something is
/// `loading`: how much of it is there, and how wide the line is.
fn circle(
    size: Pixels,
    (path, glyph): (&'static str, Pixels),
    loading: Option<(f32, f32)>,
    behind: Rgba,
) -> Div {
    let ring = loading.map(|(part, line)| loaded(size.into(), line, part, P::file_icon()));
    div()
        .size(size)
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(behind)
        .child(icon(path, glyph.into(), P::file_icon()))
        .children(ring)
}

/// What is at the left of a file.
fn sign(file: &mut File) -> Div {
    let (size, glyph) = (Size::file_size(), (file.icon, Size::file_icon()));
    let [line, small_line] = RINGS;
    let (in_badge, in_circle) = match (file.badge, file.loaded) {
        (Some(_), part) => (part.map(|part| (part, small_line)), None),
        (None, part) => (None, part.map(|part| (part, line))),
    };
    let shade = circle(size, glyph, in_circle, P::picture_time_bg()).absolute();
    let picture = file.picture.take();
    if file.press.is_some()
        && let Some(picture) = picture
    {
        let whole = Size::file_picture();
        let middle = (whole - size) / 2.0;
        let button = (!file.here).then(|| shade.left(middle).top(middle));
        let picture = cornered(over(picture), file.corners).object_fit(ObjectFit::Cover);
        let place = div().relative().size(whole).flex_shrink_0();
        let picture = place.child(picture).children(selected_over(file.corners));
        return picture.children(button);
    }
    let (behind, bubble) = if file.outgoing {
        (P::file_out(), P::bubble_out())
    } else {
        (P::file_in(), P::bubble_in())
    };
    let sign = match picture {
        Some(picture) => {
            let round = size / 2.0;
            let picture = cover(picture, size, size, round);
            let picture = picture.children(selected_over([round; 4]));
            picture.child(shade.left_0().top_0())
        }
        None => circle(size, glyph, in_circle, behind).relative(),
    };
    let badge = file.badge.map(|path| {
        let [size, at, glyph] = BADGE;
        let ring = Control::bubble(file.outgoing).style().background;
        let loading = in_badge.map(|(part, line)| {
            // What is in it begins inside the line around it
            let edge = px(line / 2.0 - 1.0);
            let ring = loaded(size.into(), line, part, P::file_icon());
            ring.left(edge).top(edge)
        });
        let badge = circle(size, (path, glyph), None, behind)
            .absolute()
            .left(at)
            .top(at);
        let badge = badge.border_1().border_color(ring.unwrap_or(bubble));
        badge.children(loading)
    });
    sign.children(badge)
}

/// `file`, to give a press handler to.
pub fn file(mut file: File) -> Div {
    let pictured = file.press.is_some() && file.picture.is_some();
    let sign = sign(&mut file);
    let differs = if pictured { PICTURED } else { NONE };
    let color = Control::bubble(file.outgoing).style().foreground;
    let color = color.unwrap_or_else(P::text_primary);
    let (meta, accent, dot) = if file.outgoing {
        (P::meta_out(), P::file_out_press(), P::file_out())
    } else {
        (P::meta_in(), P::file_in_press(), P::file_in())
    };
    let face = name_face();
    let (top, gap) = (Size::file_text_top(), Size::file_line_gap());
    let (top, name, gap) = match file.name {
        Name::Called(name) => {
            let name = line(name, face.clone(), color).text_ellipsis_middle();
            let gap = gap + differs.line_gap;
            (top + differs.text_top, name.into_any_element(), gap)
        }
        Name::Bars(heights) => {
            let line = face.line_height.unwrap_or(face.size);
            let gap = top + line + gap - px(2.0 * BARS_MIDDLE);
            (
                px(0.0),
                bars(heights, file.outgoing).into_any_element(),
                gap,
            )
        }
    };
    let small = Typeface::time();
    let small = Face {
        line_height: Some(small.size * f32::from(Size::time_line())),
        ..small
    };
    // The time is only beside the lines under the name
    let end = file.end.as_ref();
    let room = end.map_or(px(0.0), |(end, width)| end.gap + *width);
    let press = file.press.filter(|_| pictured);
    let press = press.map(|words| text(words, face, accent).mt(PRESS_GAP).mr(room));
    let note = line(file.note, small, meta);
    let note = with_dot(note, file.is_unheard.then_some(dot));
    let lines = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .pt(top)
        .pl(Size::file_gap() + differs.gap)
        .child(name)
        .child(note.mt(gap).mr(room))
        .children(press);
    let [left, beyond] = differs.out;
    let end = file.end.map(|(end, _)| {
        let place = div()
            .absolute()
            .right(-end.out.x)
            .bottom(beyond - end.out.y);
        place.child(end.element)
    });
    let margin = |space: Option<Pixels>| {
        let space = space.map_or(px(0.0), |space| space - Size::part_gap());
        space - beyond
    };
    let [over, under] = file.margins;
    let indent = Size::file_indent() - left;
    div()
        .relative()
        .flex()
        .items_start()
        .min_w(Size::file_min_width() - indent)
        .ml(indent)
        .mt(margin(over))
        .mb(margin(under))
        .child(sign)
        .child(lines)
        .children(end)
}
