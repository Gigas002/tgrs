//! What has no bubble, with the time at its corner: a sticker, a round video message or a few
//! emoji.

use rune::{El, col, el, row};

use crate::{
    atoms::{
        dot::with_dot,
        label::{strong_line, text},
        message_time::{Marks, on_chat, time_on_chat},
        reveal::hidden,
    },
    tokens::{NightPalette as P, Size, Typeface},
};

/// Between a sticker and what is beside it.
const BESIDE: f32 = 6.0;
/// How far the time beside a round video message is over it.
const OVER: f32 = 34.0;
/// How far the time and the length of one are from its lower edge, the length from its left, and
/// the time from what is over it.
const MARGIN: f32 = 4.0;
/// Corners of the panel beside it.
const RADIUS: f32 = 6.0;
/// Around a line in that: at its left and its right, and over and under it.
const LINE: [f32; 3] = [6.0, 11.0, 6.0];
/// How large an emoji's letter is that fills a space 1 wide.
const EMOJI: f32 = 0.8;
/// Around each of some emoji, and between them.
const EMOJI_GAP: f32 = 2.0;

/// What is at the corners of a picture without a bubble.
pub struct Floating<'a> {
    /// How high it is.
    pub height: f32,
    /// The user's own: the time is over it, and not beside it.
    pub outgoing: bool,
    /// How long it is, if it is a round video message.
    pub length: Option<&'a str>,
    /// Nobody has played that: a dot is after its length.
    pub is_unheard: bool,
    /// The time of the message.
    pub time: &'a str,
    /// That is seen only while the pointer is over an area that [`reveals`] it.
    ///
    /// [`reveals`]: crate::atoms::reveal::reveals
    pub time_waits: bool,
    /// The check marks after that.
    pub marks: Option<Marks<'a>>,
    /// Who the message is forwarded from.
    pub forwarded: Option<&'a str>,
    /// What it is a reply to.
    pub reply: Option<El>,
    /// A button over its lower corner.
    pub button: Option<El>,
}

/// `picture` with that at its corners.
pub fn floating(picture: El, of: Floating<'_>) -> El {
    let time = time_on_chat(of.time, of.marks).key("meta");
    let time = if of.time_waits { hidden(time) } else { time };
    let length = of.length.map(|length| {
        let mut font = Typeface::time();
        font.line_height = font.size * Size::time_line();
        let length = text(length, font, P::service_color());
        let dot = of.is_unheard.then(P::service_color);
        let length = el().center().child(with_dot(length, dot));
        on_chat(length).pin(Some(MARGIN), None, None, Some(MARGIN))
    });
    let (beside, under) = match of.length {
        Some(_) => (-OVER, MARGIN),
        None => (BESIDE, 0.0),
    };
    let panel = panel(of.forwarded, of.reply);
    let shown = el().shrink_by(0.0).child(picture).children(length);
    let button = of.button;
    if of.outgoing {
        let shown = shown.child(time.pin(None, None, Some(0.0), Some(under)));
        let panel = panel.map(|panel| panel.mr(BESIDE));
        let shown = shown.children(button);
        row().items_start().children(panel).child(shown)
    } else {
        let panel = panel.map(|panel| panel.ml(BESIDE));
        let around = col().shrink().min_h(of.height).gap(MARGIN);
        let around = if panel.is_some() {
            around.justify_between()
        } else {
            around.justify_end()
        };
        let around = around
            .children(panel)
            .child(time.self_start().ml(beside).mb(under));
        row()
            .items_end()
            .child(shown.children(button))
            .child(around)
    }
}

/// Who a message is `forwarded` from and what it is a `reply` to, on the chat's background.
fn panel(forwarded: Option<&str>, reply: Option<El>) -> Option<El> {
    let [left, right, around] = LINE;
    let forwarded = forwarded.map(|from| {
        let from = strong_line(from, Size::quote_text(), P::service_color());
        let line = el().pl(left).pr(right).py(around).child(from);
        line.key("forwarded")
    });
    (forwarded.is_some() || reply.is_some()).then(|| {
        let panel = col().shrink().radius(RADIUS).fill(P::date_pill());
        panel.children(forwarded).children(reply)
    })
}

/// One to three `emoji` as a picture, and how high it is. That of the user's `own` message has
/// room for the time under small ones.
pub fn large_emoji(emoji: &[String], own: bool) -> (El, f32) {
    let (size, side) = if emoji.len() == 1 {
        (Size::lone_emoji(), Size::lone_emoji())
    } else {
        (Size::large_emoji(), Size::large_emoji() + EMOJI_GAP)
    };
    let time = Typeface::time().size * Size::time_line() + 2.0 * Size::picture_time_y();
    let small = Size::large_emoji() + EMOJI_GAP;
    let height = if own {
        side.max(small + MARGIN + time)
    } else {
        side
    };
    let above = ((height - time).max(side) - side) / 2.0;
    let each = emoji.iter().map(|emoji| {
        let letter = text(emoji, size * EMOJI, P::text_primary());
        el().size(side, side).shrink_by(0.0).center().child(letter)
    });
    let shown = row().gap(EMOJI_GAP).pt(above).h(height).items_start();
    (shown.children(each).key("emoji"), height)
}
