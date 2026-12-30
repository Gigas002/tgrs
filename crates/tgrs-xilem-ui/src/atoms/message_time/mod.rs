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

use super::{line::line, message_text::End};
use crate::{
    arrange::{Item, Place},
    icons::svg_icon,
    tokens::Theme,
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
