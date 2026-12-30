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

/// The same for the end of a text: a part of it is out of what else is in the message, by
/// the sizes `message.timeRight` and `message.timeDown` of the theme.
pub fn time_at_end(time: &str, marks: Option<Marks<'_>>) -> End {
    let color = if marks.is_some() {
        P::meta_out()
    } else {
        P::meta_in()
    };
    let font = Typeface::time();
    let marked = marks.map_or(0.0, |marks| Size::message_mark_gap() + room(marks));
    let width = measure(time, &[], font, None).0 + marked - Size::time_right();
    let height = font.size * Size::time_line() - Size::time_down();
    let shown = message_time(time, marks, color, P::message_sent());
    End {
        element: el().key("meta").w(width).h(height).child(shown.pin(
            Some(0.0),
            Some(0.0),
            None,
            None,
        )),
        width,
        gap: Size::time_gap(),
    }
}
