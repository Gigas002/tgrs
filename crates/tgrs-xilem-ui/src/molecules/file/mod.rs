//! A file, a song or a voice message: a circle, and beside it what it is called.

use xilem::{
    AnyWidgetView, Color, ImageBrush, WidgetView,
    masonry::{
        imaging::Painter,
        kurbo::{Insets, Rect},
        layout::{Length, UnitPoint},
        properties::types::CrossAxisAlignment,
    },
    style::Style,
    view::{FlexExt, ZStackExt, canvas, flex_row, sized_box, transformed, zstack},
};

use crate::{
    arrange::{Item, Place, column, rows},
    atoms::{
        dot::with_dot,
        line::{line, line_with_end},
        message_text::End,
        picture::photo_under,
        spinner::loaded,
    },
    icons::svg_icon,
    tokens::{Spacing, Theme},
};

#[cfg(test)]
mod tests;

/// How large the smaller circle is, where it is on the other, and how large its icon is.
const BADGE: [f64; 3] = [20.0, 28.0, 14.0];
/// How wide the line around it is.
const EDGE: f64 = 1.0;
/// How wide the line is that shows how much is loaded: in the circle, and in the smaller one.
const RINGS: [f64; 2] = [3.0, 2.0];
/// How wide a bar of a waveform is, and the space after it.
const BAR: [f64; 2] = [2.0, 1.0];
/// How much lower than the circle the middle of the bars is.
const BARS_MIDDLE: f64 = 11.0;

/// What is different where a picture is in place of the circle.
struct Difference {
    /// How far it stands out of what else is in the bubble: at the left, and over and under it.
    out: [f64; 2],
    /// More space beside it.
    gap: f64,
    /// How much lower the name begins.
    text_top: f64,
    /// More space under the name.
    line_gap: f64,
}

const NONE: Difference = Difference {
    out: [0.0; 2],
    gap: 0.0,
    text_top: 0.0,
    line_gap: 0.0,
};
const PICTURED: Difference = Difference {
    out: [6.0, 2.0],
    gap: 3.0,
    text_top: 1.0,
    line_gap: -2.0,
};
/// The space over what a press does.
const PRESS_GAP: f64 = 6.0;

/// What is beside the circle.
#[derive(Debug, Clone)]
pub enum Name {
    /// What the file is called.
    Called(String),
    /// How high the bars of a voice message are.
    Bars(Vec<f32>),
}

/// A file in a message.
pub struct File<State: 'static> {
    /// The SVG in the circle.
    pub icon: &'static str,
    /// The SVG in a smaller circle on that.
    pub badge: Option<&'static str>,
    /// Its picture: in the circle, or in place of it.
    pub picture: Option<ImageBrush>,
    /// How much of it is there, from 0 to 1, while it is loaded: a ring in the smaller circle
    /// shows it, or in the other if there is none.
    pub loaded: Option<f32>,
    /// What it is.
    pub name: Name,
    /// How long and how large it is.
    pub note: String,
    /// It is a voice message that nobody has played: a dot is after that.
    pub is_unheard: bool,
    /// What a press on a document does; its picture is in place of the circle then.
    pub press: Option<&'static str>,
    /// How round the corners of that picture are, from the top left on.
    pub corners: [f64; 4],
    /// It is downloaded: that picture has no circle on it.
    pub here: bool,
    /// The message is the user's own.
    pub outgoing: bool,
    /// The space over it, and under it, to what is there in the bubble.
    pub margins: [Option<f64>; 2],
    /// What its last line ends with.
    pub end: Option<End<State>>,
}

/// How many bars a voice message has room for where a message is `width` wide.
pub fn most_bars(width: f64, sizes: &Spacing) -> usize {
    let [bar, gap] = BAR;
    let room = width - sizes.file_indent - sizes.file_size - sizes.file_gap;
    ((room + gap) / (bar + gap)).max(1.0) as usize
}

/// `heights` as bars beside each other in `color`.
fn bars<State: 'static>(heights: Vec<f32>, color: Color) -> impl WidgetView<State> + use<State> {
    let [bar, gap] = BAR;
    let width = heights.len() as f64 * (bar + gap) - gap;
    canvas(move |_: &mut State, _, scene, _| {
        let mut painter = Painter::new(scene);
        for (at, height) in heights.iter().enumerate() {
            let left = at as f64 * (bar + gap);
            let half = f64::from(*height) / 2.0;
            let bar = Rect::new(left, BARS_MIDDLE - half, left + bar, BARS_MIDDLE + half);
            painter.fill(bar, color).draw();
        }
    })
    .dims((Length::px(width), Length::px(2.0 * BARS_MIDDLE)))
}

/// A circle of the color `behind`, `size` large with an icon in it, and a ring if something is
/// `loading`: how much of it is there, and how wide the line is.
fn circle<State: 'static>(
    size: f64,
    (path, glyph): (&'static str, f64),
    loading: Option<(f32, f64)>,
    behind: Color,
    theme: &Theme,
) -> impl WidgetView<State> + use<State> {
    let color = theme.palette.file_icon;
    let ring = loading.map(|(part, line)| loaded(size, line, part, color, theme.motion));
    zstack((svg_icon(path, color, glyph), ring))
        .alignment(UnitPoint::CENTER)
        .background_color(behind)
        .corner_radius(Length::px(size / 2.0))
        .dims((Length::px(size), Length::px(size)))
}

/// What is at the left of `file`, and how high it is.
fn sign<State: 'static>(file: &mut File<State>, theme: &Theme) -> (Box<AnyWidgetView<State>>, f64) {
    let (palette, sizes) = (&theme.palette, &theme.spacing);
    let (size, icon) = (sizes.file_size, (file.icon, sizes.file_icon));
    let [line, small_line] = RINGS;
    let (in_badge, in_circle) = match (file.badge, file.loaded) {
        (Some(_), part) => (part.map(|part| (part, small_line)), None),
        (None, part) => (None, part.map(|part| (part, line))),
    };
    let shade = palette.picture_time_bg;
    let shade = |shown: bool| shown.then(|| circle(size, icon, in_circle, shade, theme));
    let picture = file.picture.take();
    if let (Some(_), Some(picture)) = (file.press, &picture) {
        let whole = sizes.file_picture;
        let picture = photo_under(theme.over_pictures(), picture.clone().into(), file.corners);
        let sign = zstack((picture, shade(!file.here)))
            .alignment(UnitPoint::CENTER)
            .dims((Length::px(whole), Length::px(whole)));
        return (sign.boxed(), whole);
    }
    let (behind, bubble) = if file.outgoing {
        (palette.file_out, palette.bubble_out)
    } else {
        (palette.file_in, palette.bubble_in)
    };
    let sign = match picture {
        Some(picture) => {
            let picture = photo_under(theme.over_pictures(), picture.into(), [size / 2.0; 4]);
            zstack((picture, shade(true))).boxed()
        }
        None => circle(size, icon, in_circle, behind, theme).boxed(),
    };
    let badge = file.badge.map(|path| {
        let [size, at, glyph] = BADGE;
        let ring = theme.controls.bubble(file.outgoing).background;
        let inner = size - 2.0 * EDGE;
        let badge = circle(inner, (path, glyph), None, behind, theme);
        let color = palette.file_icon;
        let loading = in_badge.map(|(part, line)| loaded(size, line, part, color, theme.motion));
        let badge = zstack((badge, loading))
            .alignment(UnitPoint::CENTER)
            .background_color(ring.unwrap_or(bubble))
            .corner_radius(Length::px(size / 2.0))
            .dims((Length::px(size), Length::px(size)));
        let badge = transformed(badge).translate((at, at));
        badge.alignment(UnitPoint::TOP_LEFT)
    });
    let sign = zstack((sign, badge)).dims((Length::px(size), Length::px(size)));
    (sign.boxed(), size)
}

/// `file` in its bubble, which does what `pressed` makes of it.
pub fn file<State: 'static, V: WidgetView<State>>(
    mut file: File<State>,
    theme: Theme,
    pressed: impl FnOnce(Box<AnyWidgetView<State>>) -> V,
) -> Item<State> {
    let (palette, sizes) = (theme.palette, theme.spacing);
    let pictured = file.press.is_some() && file.picture.is_some();
    let (sign, high) = sign(&mut file, &theme);
    let differs = if pictured { PICTURED } else { NONE };
    let (meta, accent, wave) = if file.outgoing {
        (
            palette.meta_out,
            palette.file_out_press,
            palette.file_out_wave,
        )
    } else {
        (palette.meta_in, palette.file_in_press, palette.file_in_wave)
    };
    let face = theme.faces.message;
    let name_line = (f64::from(face.size) * sizes.message_line).round();
    let face = face.in_lines(name_line as f32).bold();
    let small = theme.faces.time;
    let small_line = f64::from(small.size) * sizes.time_line;
    let small = small.in_lines(small_line as f32);

    // Where the lines under the name begin
    let under = sizes.file_text_top + name_line + sizes.file_line_gap;
    let under = under + differs.text_top + differs.line_gap;
    let name = match file.name {
        Name::Called(name) => {
            let color = theme.controls.bubble(file.outgoing).foreground;
            let name = line_with_end(&name, face, color.unwrap_or(palette.text_primary));
            let top = sizes.file_text_top + differs.text_top;
            let gap = under - top - name_line;
            Item::new(Place::Start, name).around(Insets::new(0.0, top, 0.0, gap))
        }
        Name::Bars(heights) => {
            let gap = under - 2.0 * BARS_MIDDLE;
            Item::new(Place::Start, bars(heights, wave)).around(Insets::new(0.0, 0.0, 0.0, gap))
        }
    };
    let dot = if file.outgoing {
        palette.file_out
    } else {
        palette.file_in
    };
    let note = with_dot(
        line(&file.note, small, meta),
        file.is_unheard.then_some(dot),
    );
    let mut lines = vec![Item::new(Place::Start, note)];
    let mut left = high - under - small_line;
    if let Some(words) = file.press.filter(|_| pictured) {
        let words = line(words, face, accent);
        let above = Insets::new(0.0, PRESS_GAP, 0.0, 0.0);
        lines.push(Item::new(Place::Start, words).around(above));
        left -= PRESS_GAP + name_line;
    }
    // The time is beside them only, where the circle or the picture ends
    let lines = Item::new(Place::Start, column(0.0, lines));
    let mut lines = vec![lines.around(Insets::new(0.0, 0.0, 0.0, left.max(0.0)))];
    let [out_left, beyond] = differs.out;
    if let Some(end) = file.end {
        let around = Insets::new(end.gap, 0.0, -end.out.x, beyond - end.out.y);
        lines.push(Item::new(Place::End, end.view).around(around));
    }
    let lines = column(0.0, vec![name, Item::new(Place::Whole, rows(0.0, lines))]);
    let row = flex_row((sign, lines.flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::px(sizes.file_gap + differs.gap));
    let indent = sizes.file_indent - out_left;
    let least = sized_box(zstack::<State, (), _>(()));
    let least = least.dims((Length::px(sizes.file_min_width - indent), Length::ZERO));
    let row = vec![Item::new(Place::Whole, row), Item::new(Place::Start, least)];
    let row = column(0.0, row);
    let margin = |space: Option<f64>| {
        let space = space.map_or(0.0, |space| space - sizes.part_gap);
        space - beyond
    };
    let [over, under] = file.margins;
    let around = Insets::new(indent, margin(over), 0.0, margin(under));
    Item::new(Place::Whole, pressed(row.boxed())).around(around)
}
