//! What has no bubble, with the time at its corner: a sticker or a round video message.

use rune::{El, el, row};

use crate::{
    atoms::{
        label::text,
        message_time::{Marks, on_chat, time_on_chat},
    },
    tokens::{NightPalette as P, Size, Typeface},
};

/// Between a sticker and the time beside it.
const BESIDE: f32 = 6.0;
/// How far the time beside a round video message is over it.
const OVER: f32 = 34.0;
/// How far the time and the length of one are from its lower edge, and the length from its left.
const MARGIN: f32 = 4.0;

/// What is at the corners of a picture without a bubble.
pub struct Floating<'a> {
    /// The user's own: the time is over it, and not beside it.
    pub outgoing: bool,
    /// How long it is, if it is a round video message.
    pub length: Option<&'a str>,
    /// The time of the message.
    pub time: &'a str,
    /// The check marks after that.
    pub marks: Option<Marks<'a>>,
}

/// `picture` with that at its corners.
pub fn floating(picture: El, of: &Floating<'_>) -> El {
    let time = time_on_chat(of.time, of.marks).key("meta");
    let length = of.length.map(|length| {
        let mut font = Typeface::time();
        font.line_height = font.size * Size::time_line();
        let length = el().center().child(text(length, font, P::service_color()));
        on_chat(length).pin(Some(MARGIN), None, None, Some(MARGIN))
    });
    let (beside, under) = match of.length {
        Some(_) => (-OVER, MARGIN),
        None => (BESIDE, 0.0),
    };
    let shown = el().shrink_by(0.0).child(picture).children(length);
    if of.outgoing {
        shown.child(time.pin(None, None, Some(0.0), Some(under)))
    } else {
        row()
            .items_end()
            .child(shown)
            .child(time.ml(beside).mb(under))
    }
}
