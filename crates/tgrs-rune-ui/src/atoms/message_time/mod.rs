//! The time of a message, and what became of it.

use rune::{Color, El, el, row, text::measure};

use super::{label::text, message_text::End};
use crate::{
    icons::icon,
    tokens::{NightPalette as P, Size, Typeface},
};

/// The check marks after the time of a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Marks<'a> {
    /// Their picture.
    pub path: &'a str,
    /// There are two: the message was read.
    pub two: bool,
}

/// The time of a message in `color`, with its check marks.
pub fn message_time(time: &str, marks: Option<Marks<'_>>, color: Color, marked: Color) -> El {
    let mut font = Typeface::time();
    font.line_height = font.size * Size::time_line();
    let marks = marks.map(|marks| {
        let size = Size::message_mark();
        icon(marks.path, size, marked).mr(room(marks) - size)
    });
    row()
        .items_center()
        .gap(Size::message_mark_gap())
        .child(text(time, font, color))
        .children(marks)
}

/// How wide the check marks are, without what stands out of that.
fn room(marks: Marks<'_>) -> f32 {
    if marks.two {
        Size::read_room()
    } else {
        Size::sent_room()
    }
}

/// How wide [`message_time`] is.
fn time_width(time: &str, marks: Option<Marks<'_>>) -> f32 {
    let marked = marks.map_or(0.0, |marks| Size::message_mark_gap() + room(marks));
    measure(time, &[], Typeface::time(), None).0 + marked
}

/// The same on a picture, and how wide it is.
pub fn time_on_picture(time: &str, marks: Option<Marks<'_>>) -> (El, f32) {
    let color = P::picture_time();
    let shown = message_time(time, marks, color, color);
    (on_picture(shown), width_on_chat(time, marks))
}

/// The same on the background of the chat, or on a picture that is in no bubble.
pub fn time_on_chat(time: &str, marks: Option<Marks<'_>>) -> El {
    let color = P::service_color();
    on_chat(message_time(time, marks, color, color))
}

/// How wide that is.
pub fn width_on_chat(time: &str, marks: Option<Marks<'_>>) -> f32 {
    time_width(time, marks) + 2.0 * Size::picture_time_x()
}

/// Something written there.
pub fn on_chat(words: El) -> El {
    /// Corners.
    const RADIUS: f32 = 6.0;
    on_picture(words).radius(RADIUS).fill(P::date_pill())
}

/// Something written on a picture.
pub fn on_picture(words: El) -> El {
    let line = Typeface::time().size * Size::time_line();
    let [x, y] = [Size::picture_time_x(), Size::picture_time_y()];
    let height = line + 2.0 * y;
    words
        .h(height)
        .px(x)
        .shrink_by(0.0)
        .radius(height / 2.0)
        .fill(P::picture_time_bg())
}

/// The same for the end of a text: a part of it is out of what else is in the message, by
/// the sizes `message.timeRight` and `message.timeDown` of the theme.
pub fn time_at_end(time: &str, marks: Option<Marks<'_>>) -> End {
    let color = if marks.is_some() {
        P::meta_out()
    } else {
        P::meta_in()
    };
    let width = time_width(time, marks) - Size::time_right();
    let height = Typeface::time().size * Size::time_line() - Size::time_down();
    let shown = message_time(time, marks, color, P::message_sent());
    End {
        element: el().key("meta").w(width).h(height).child(shown.pin(
            Some(0.0),
            Some(0.0),
            None,
            None,
        )),
        width,
        height,
        gap: Size::time_gap(),
    }
}
