//! When a message was sent, and whether it was read.

use gpui::{Div, Pixels, Rgba, SharedString, div, point, prelude::*, px};

use super::{button::icon, label::text, selectable_text::End};
use crate::tokens::{Face, NightPalette as P, Size, Typeface};

/// The check marks of a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Marks {
    /// Their SVG.
    pub path: &'static str,
    /// There are two of them.
    pub two: bool,
}

/// The font of the time.
pub(crate) fn time_face() -> Face {
    let face = Typeface::time();
    Face {
        line_height: Some(face.size * f32::from(Size::time_line())),
        ..face
    }
}

/// The time of a message in `color`, with its check marks.
pub fn message_time(
    time: impl Into<SharedString>,
    marks: Option<Marks>,
    color: Rgba,
    marked: Rgba,
) -> Div {
    let marks = marks.map(|marks| {
        let size = Size::message_mark();
        icon(marks.path, size.into(), marked).mr(room(marks) - size)
    });
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap(Size::message_mark_gap())
        .child(text(time, time_face(), color))
        .children(marks)
}

/// How wide the check marks are, without what stands out of that.
fn room(marks: Marks) -> Pixels {
    if marks.two {
        Size::read_room()
    } else {
        Size::sent_room()
    }
}

/// The same for the end of a text: a part of it is out of what else is in the message, by
/// the sizes `message.timeRight` and `message.timeDown` of the theme.
pub fn time_at_end(time: impl Into<SharedString>, marks: Option<Marks>) -> End {
    let color = if marks.is_some() {
        P::meta_out()
    } else {
        P::meta_in()
    };
    End {
        element: message_time(time, marks, color, P::message_sent()).into_any_element(),
        gap: Size::time_gap(),
        out: point(Size::time_right(), Size::time_down()),
    }
}

impl End {
    /// It after what isn't a text: at the right.
    pub fn alone(self) -> Div {
        div()
            .flex()
            .flex_shrink_0()
            .self_end()
            .mr(px(0.0) - self.out.x)
            .mb(px(0.0) - self.out.y)
            .child(self.element)
    }
}
