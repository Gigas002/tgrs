//! When a message was sent, and whether it was read.

use gpui::{Div, Pixels, Rgba, SharedString, div, point, prelude::*, px};

use super::{button::icon, dot::with_dot, label::text, selectable_text::End};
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
fn time_face() -> Face {
    let face = Typeface::time();
    Face {
        line_height: Some(face.size * f32::from(Size::time_line())),
        ..face
    }
}

/// How long a video is, on it.
pub fn length_on_picture(length: impl Into<SharedString>) -> Div {
    on_picture(text(length, time_face(), P::picture_time()))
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

/// The same on a picture.
pub fn time_on_picture(time: impl Into<SharedString>, marks: Option<Marks>) -> Div {
    let color = P::picture_time();
    on_picture(message_time(time, marks, color, color))
}

/// The same on the background of the chat, or on a picture that is in no bubble.
pub fn time_on_chat(time: impl Into<SharedString>, marks: Option<Marks>) -> Div {
    let color = P::service_color();
    on_chat(message_time(time, marks, color, color))
}

/// How long a round video message is, on it, and whether nobody has played it.
pub fn length_on_chat(length: impl Into<SharedString>, is_unheard: bool) -> Div {
    let color = P::service_color();
    let length = text(length, time_face(), color);
    on_chat(with_dot(length, is_unheard.then_some(color)))
}

/// Something written there.
fn on_chat(words: impl IntoElement) -> Div {
    /// Corners.
    const RADIUS: Pixels = px(6.0);
    on_picture(words).rounded(RADIUS).bg(P::date_pill())
}

/// How high what is behind the time on a picture is.
pub(crate) fn pill_height() -> Pixels {
    let line = Typeface::time().size * f32::from(Size::time_line());
    line + Size::picture_time_y() * 2.0
}

/// Something written on a picture.
fn on_picture(words: impl IntoElement) -> Div {
    let height = pill_height();
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .h(height)
        .px(Size::picture_time_x())
        .rounded(height / 2.0)
        .bg(P::picture_time_bg())
        .child(words)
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
