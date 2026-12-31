//! What has no bubble, with the time at its corner: a sticker or a round video message.

use xilem::{
    WidgetView,
    masonry::{
        layout::{Length, UnitPoint},
        properties::Padding,
    },
    style::Style,
    view::{ZStackExt, sized_box, zstack},
};

use crate::{
    atoms::message_time::{Marks, length_on_chat, time_on_chat},
    tokens::Theme,
};

/// Between a sticker and the time beside it.
const BESIDE: f64 = 6.0;
/// How far the time beside a round video message is over it.
const OVER: f64 = 34.0;
/// How far the time and the length of one are from its lower edge, and the length from its left.
const MARGIN: f64 = 4.0;

/// What is at the corners of a picture without a bubble.
#[derive(Debug, Clone, Copy)]
pub struct Floating<'a> {
    /// How wide it is.
    pub width: f64,
    /// The user's own: the time is over it, and not beside it.
    pub outgoing: bool,
    /// How long it is, if it is a round video message.
    pub length: Option<&'a str>,
    /// The time of the message.
    pub time: &'a str,
    /// The check marks after that.
    pub marks: Option<Marks>,
}

/// `picture` with that at its corners.
pub fn floating<State: 'static, V: WidgetView<State>>(
    picture: V,
    of: Floating<'_>,
    theme: Theme,
) -> impl WidgetView<State> + use<State, V> {
    let time = time_on_chat(of.time, of.marks, theme);
    let (beside, under) = match of.length {
        Some(_) => (-OVER, MARGIN),
        None => (BESIDE, 0.0),
    };
    let at_left = |left: f64, bottom: f64| Padding {
        left: Length::px(left),
        bottom: Length::px(bottom),
        ..Padding::ZERO
    };
    let (left, corner) = if of.outgoing {
        (0.0, UnitPoint::BOTTOM_RIGHT)
    } else {
        ((of.width + beside).max(0.0), UnitPoint::BOTTOM_LEFT)
    };
    let time = sized_box(time).padding(at_left(left, under));
    let length = of.length.map(|length| {
        let length = sized_box(length_on_chat(length, theme)).padding(at_left(MARGIN, MARGIN));
        length.alignment(UnitPoint::BOTTOM_LEFT)
    });
    zstack((picture, length, time.alignment(corner))).alignment(UnitPoint::BOTTOM_LEFT)
}
