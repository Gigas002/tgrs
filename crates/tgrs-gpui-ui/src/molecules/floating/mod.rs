//! What has no bubble, with the time at its corner: a sticker or a round video message.

use gpui::{Div, Pixels, SharedString, div, prelude::*, px};

use crate::atoms::message_time::{Marks, length_on_chat, time_on_chat};

/// Between a sticker and the time beside it.
const BESIDE: Pixels = px(6.0);
/// How far the time beside a round video message is over it.
const OVER: Pixels = px(34.0);
/// How far the time and the length of one are from its lower edge, and the length from its left.
const MARGIN: Pixels = px(4.0);

/// What is at the corners of a picture without a bubble.
pub struct Floating {
    /// The user's own: the time is over it, and not beside it.
    pub outgoing: bool,
    /// How long it is, if it is a round video message.
    pub length: Option<SharedString>,
    /// The time of the message.
    pub time: SharedString,
    /// The check marks after that.
    pub marks: Option<Marks>,
}

/// `picture` with that at its corners.
pub fn floating(picture: impl IntoElement, of: Floating) -> Div {
    let time = time_on_chat(of.time, of.marks);
    let (beside, under) = if of.length.is_some() {
        (-OVER, MARGIN)
    } else {
        (BESIDE, px(0.0))
    };
    let length = of.length.map(length_on_chat);
    let length = length.map(|length| length.absolute().left(MARGIN).bottom(MARGIN));
    let shown = div().relative().flex_shrink_0().child(picture);
    let shown = shown.children(length);
    if of.outgoing {
        shown.child(time.absolute().right_0().bottom(under))
    } else {
        div()
            .flex()
            .items_end()
            .child(shown)
            .child(time.ml(beside).mb(under))
    }
}
