//! When a message was sent, and whether it was read.

use xilem::{
    Color, WidgetView,
    masonry::{
        kurbo::{Insets, Vec2},
        layout::{Dim, Length, UnitPoint},
        properties::types::CrossAxisAlignment,
    },
    style::Style,
    view::{flex_row, zstack},
};

use super::{dot::with_dot, line::line, message_text::End};
use crate::{
    arrange::{Item, Place},
    icons::svg_icon,
    tokens::{Theme, sides},
};

/// The check marks of a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Marks {
    /// Their SVG.
    pub path: &'static str,
    /// There are two of them.
    pub two: bool,
}

/// `marks` in `color`, `size` high, in the room there is for one and for two; what stands out
/// of that is over what is beside them.
pub(crate) fn check_marks<State: 'static>(
    marks: Marks,
    color: Color,
    size: f64,
    [one, two]: [f64; 2],
) -> impl WidgetView<State> + use<State> {
    let room = if marks.two { two } else { one };
    zstack((svg_icon(marks.path, color, size),))
        .alignment(UnitPoint::LEFT)
        .dims((Length::px(room), Length::px(size)))
}

/// The `time` of a message in `color`, with its check marks in `marked`.
pub fn message_time<State: 'static>(
    time: &str,
    marks: Option<Marks>,
    [color, marked]: [Color; 2],
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    let (face, sizes) = (theme.faces.time, theme.spacing);
    let high = f64::from(face.size) * sizes.time_line;
    let room = [sizes.sent_room, sizes.read_room];
    let marks = marks.map(|marks| check_marks(marks, marked, sizes.message_mark, room));
    flex_row((line(time, face.in_lines(high as f32), color), marks))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(sizes.message_mark_gap))
        .dims((Dim::MaxContent, Dim::MaxContent))
}

/// The same on a picture. Only its room is there if it isn't `seen`.
pub fn time_on_picture<State: 'static>(
    time: &str,
    marks: Option<Marks>,
    seen: bool,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    let theme = if seen { theme } else { without_time(theme) };
    let color = theme.palette.picture_time;
    on_picture(message_time(time, marks, [color; 2], theme), theme)
}

/// The same on the background of the chat, or on a picture that is in no bubble.
pub fn time_on_chat<State: 'static>(
    time: &str,
    marks: Option<Marks>,
    seen: bool,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    let theme = if seen { theme } else { without_time(theme) };
    let color = theme.palette.service_color;
    on_chat(message_time(time, marks, [color; 2], theme), theme)
}

/// `theme` in which nothing of these is drawn.
fn without_time(mut theme: Theme) -> Theme {
    let palette = &mut theme.palette;
    for color in [
        &mut palette.picture_time,
        &mut palette.picture_time_bg,
        &mut palette.service_color,
        &mut palette.date_pill,
    ] {
        *color = Color::TRANSPARENT;
    }
    theme
}

/// How long a round video message is, on it, and whether nobody has played it.
pub fn length_on_chat<State: 'static>(
    length: &str,
    is_unheard: bool,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    let face = theme.faces.time;
    let face = face.in_lines(face.size * theme.spacing.time_line as f32);
    let color = theme.palette.service_color;
    let length = with_dot(line(length, face, color), is_unheard.then_some(color));
    on_chat(length, theme)
}

/// How long a video is, on its picture.
pub fn length_on_picture<State: 'static>(
    length: &str,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    let face = theme.faces.time;
    let face = face.in_lines(face.size * theme.spacing.time_line as f32);
    on_picture(line(length, face, theme.palette.picture_time), theme)
}

/// Something written on a picture.
fn on_picture<State: 'static, V: WidgetView<State>>(
    words: V,
    theme: Theme,
) -> impl WidgetView<State> + use<State, V> {
    pill(words, None, theme.palette.picture_time_bg, theme)
}

/// Something written on the background of the chat.
fn on_chat<State: 'static, V: WidgetView<State>>(
    words: V,
    theme: Theme,
) -> impl WidgetView<State> + use<State, V> {
    /// Corners.
    const RADIUS: f64 = 6.0;
    pill(words, Some(RADIUS), theme.palette.date_pill, theme)
}

/// How high such a background is.
pub(crate) fn pill_height(theme: &Theme) -> f64 {
    let line = f64::from(theme.faces.time.size) * theme.spacing.time_line;
    line + theme.spacing.picture_time_y * 2.0
}

/// `words` on a `background` with corners of this `radius`, or as round as they can be.
fn pill<State: 'static, V: WidgetView<State>>(
    words: V,
    radius: Option<f64>,
    background: Color,
    theme: Theme,
) -> impl WidgetView<State> + use<State, V> {
    let height = pill_height(&theme);
    let words = zstack((words,)).alignment(UnitPoint::CENTER);
    words
        .padding(sides([theme.spacing.picture_time_x, 0.0]))
        .background_color(background)
        .corner_radius(Length::px(radius.unwrap_or(height / 2.0)))
        .dims((Dim::MaxContent, Length::px(height)))
}

/// The same for the end of a text: a part of it is out of what else is in the message, by
/// the sizes `message.timeRight` and `message.timeDown` of the theme.
pub fn time_at_end<State: 'static>(time: &str, marks: Option<Marks>, theme: Theme) -> End<State> {
    let (palette, sizes) = (theme.palette, theme.spacing);
    let color = if marks.is_some() {
        palette.meta_out
    } else {
        palette.meta_in
    };
    End {
        view: message_time(time, marks, [color, palette.message_sent], theme).boxed(),
        gap: sizes.time_gap,
        out: Vec2::new(sizes.time_right, sizes.time_down),
    }
}

impl<State: 'static, Action: 'static> End<State, Action> {
    /// It after what isn't a text, at the right, `gap` from what is before it.
    pub fn alone(self, gap: f64) -> Item<State, Action> {
        let around = Insets::new(gap, 0.0, -self.out.x, -self.out.y);
        Item::new(Place::End, self.view).around(around)
    }
}
