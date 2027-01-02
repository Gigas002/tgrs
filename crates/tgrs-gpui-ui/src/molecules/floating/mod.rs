//! What has no bubble, with the time at its corner: a sticker, a round video message or a few
//! emoji.

use gpui::{AnyElement, Div, Pixels, SharedString, div, prelude::*, px};

use crate::{
    atoms::{
        label::{line, text},
        message_time::{Marks, length_on_chat, pill_height, time_on_chat},
        reveal::hidden,
    },
    tokens::{Face, NightPalette as P, Size},
};

/// Between a sticker and what is beside it.
const BESIDE: Pixels = px(6.0);
/// How far the time beside a round video message is over it.
const OVER: Pixels = px(34.0);
/// How far the time and the length of one are from its lower edge, the length from its left, and
/// the time from what is over it.
const MARGIN: Pixels = px(4.0);
/// Corners of the panel beside it.
const RADIUS: Pixels = px(6.0);
/// Around a line in that: at its left and its right, and over and under it.
const LINE: [Pixels; 3] = [px(6.0), px(11.0), px(6.0)];
/// How large an emoji's letter is that fills a space 1 wide.
const EMOJI: f32 = 0.8;
/// Around each of some emoji, and between them.
const EMOJI_GAP: Pixels = px(2.0);

/// What is at the corners of a picture without a bubble.
pub struct Floating {
    /// How high it is.
    pub height: Pixels,
    /// The user's own: the time is over it, and not beside it.
    pub outgoing: bool,
    /// How long it is, if it is a round video message.
    pub length: Option<SharedString>,
    /// Nobody has played that: a dot is after its length.
    pub is_unheard: bool,
    /// The time of the message.
    pub time: SharedString,
    /// That is seen only while the pointer is over an area that [`reveals`] it.
    ///
    /// [`reveals`]: crate::atoms::reveal::reveals
    pub time_waits: bool,
    /// The check marks after that.
    pub marks: Option<Marks>,
    /// Who the message is forwarded from.
    pub forwarded: Option<SharedString>,
    /// What it is a reply to.
    pub reply: Option<AnyElement>,
    /// A button over its lower corner.
    pub button: Option<AnyElement>,
}

/// `picture` with that at its corners.
pub fn floating(picture: impl IntoElement, of: Floating) -> Div {
    let time = time_on_chat(of.time, of.marks);
    let time = if of.time_waits { hidden(time) } else { time };
    let (beside, under) = if of.length.is_some() {
        (-OVER, MARGIN)
    } else {
        (BESIDE, px(0.0))
    };
    let length = of
        .length
        .map(|length| length_on_chat(length, of.is_unheard));
    let length = length.map(|length| length.absolute().left(MARGIN).bottom(MARGIN));
    let panel = panel(of.forwarded, of.reply);
    let shown = div().relative().flex_shrink_0().child(picture);
    let shown = shown.children(length);
    let all = div().flex().min_w_0();
    if of.outgoing {
        all.items_start()
            .children(panel.map(|panel| panel.mr(BESIDE)))
            .child(
                shown
                    .child(time.absolute().right_0().bottom(under))
                    .children(of.button),
            )
    } else {
        let around = div().flex().flex_col().min_w_0().min_h(of.height);
        let around = around.items_start().gap(MARGIN);
        let around = if panel.is_some() {
            around.justify_between()
        } else {
            around.justify_end()
        };
        all.items_end().child(shown.children(of.button)).child(
            around
                .children(panel.map(|panel| panel.ml(BESIDE)))
                .child(time.ml(beside).mb(under)),
        )
    }
}

/// Who a message is `forwarded` from and what it is a `reply` to, on the chat's background.
fn panel(forwarded: Option<SharedString>, reply: Option<AnyElement>) -> Option<Div> {
    let [left, right, around] = LINE;
    let forwarded = forwarded.map(|from| {
        let face = Face::from(Size::quote_text()).bold();
        let from = line(from, face, P::service_color());
        div().min_w_0().pl(left).pr(right).py(around).child(from)
    });
    (forwarded.is_some() || reply.is_some()).then(|| {
        let panel = div().flex().flex_col().min_w_0().max_w_full();
        let panel = panel.rounded(RADIUS).bg(P::date_pill());
        panel.children(forwarded).children(reply)
    })
}

/// One to three `emoji` as a picture, and how high it is. That of the user's `own` message has
/// room for the time under small ones.
pub fn large_emoji(emoji: &[String], own: bool) -> (Div, Pixels) {
    let small = Size::large_emoji() + EMOJI_GAP;
    let (size, side) = if emoji.len() == 1 {
        (Size::lone_emoji(), Size::lone_emoji())
    } else {
        (Size::large_emoji(), small)
    };
    let time = pill_height();
    let height = if own {
        side.max(small + MARGIN + time)
    } else {
        side
    };
    let above = ((height - time).max(side) - side) / 2.0;
    let each = emoji.iter().map(|emoji| {
        let face = Face {
            line_height: Some(side),
            ..Face::from(size * EMOJI)
        };
        let letter = text(emoji.clone(), face, P::text_primary());
        let space = div().size(side).flex().flex_shrink_0().justify_center();
        space.child(letter)
    });
    let shown = div().flex().gap(EMOJI_GAP).pt(above).h(height);
    (shown.children(each), height)
}
