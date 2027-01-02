//! What is only there at times in a chat slides to its place and away from it, as in Telegram
//! Desktop, if the theme wants that.

use rune::{Anim, Curve, Easing, Edge, El, Transition, row};

use crate::tokens::{Motion, Size};

/// Seconds the bar for selected messages needs, a button over the corner, and a mark.
const BAR: f32 = 0.2;
const BUTTON: f32 = 0.15;
const MARK: f32 = 0.12;
/// A button at a corner of a message needs this to come, and the one to react to open.
const COMING: f32 = 0.12;
const OPENING: f32 = 0.3;
/// What is left of a way when something is out of sight, and may fade.
const OUT_OF_SIGHT: f32 = 0.01;
/// How far beside its place a mark comes from.
const BESIDE: f32 = 15.0;

/// `easeOutCirc`, and an even one.
const OUT: Easing = Easing::cubic(0.0, 0.55, 0.45, 1.0);
const EVEN: Easing = Easing::cubic(0.0, 0.0, 1.0, 1.0);

fn curve(seconds: f32, easing: Easing) -> Anim {
    Curve::tween(seconds, easing).into()
}

/// `element` comes from there, that far from its place, and goes there.
fn sliding(element: El, [x, y]: [f32; 2], motion: Anim) -> El {
    element
        .transition(Transition::offset(x, y).fade_last(OUT_OF_SIGHT))
        .transition_motion(motion, motion)
}

/// What `fill` puts in the bar at the top of a chat, which is `place`, `high` and has the key
/// `name`: the bar `for_selected` messages comes from over it, and the other one goes under it.
pub fn top_bar(
    place: El,
    high: f32,
    (name, for_selected): (&str, bool),
    fill: impl FnOnce(El) -> El,
) -> El {
    if !Motion::get().sliding_chat {
        return fill(place.key(name));
    }
    let inside = row().w_full().h(high).shrink_by(0.0).items_center();
    let inside = fill(inside.key(name));
    let from = if for_selected { -high } else { high };
    let inside = sliding(inside, [0.0, from], curve(BAR, OUT));
    place.key("top-bar").clip_x().clip_y().child(inside)
}

/// A button over the corner of the messages, which are `under` it: from there, or else from the
/// side. It goes up by and by when there is one more under it.
pub fn corner(button: El, under: bool) -> El {
    if !Motion::get().sliding_chat {
        return button;
    }
    let size = Size::corner_button();
    let from = if under {
        [0.0, size + Size::corner_bottom()]
    } else {
        [size + Size::corner_right(), 0.0]
    };
    let motion = curve(BUTTON, EVEN);
    sliding(button, from, motion).frame_motion(motion)
}

/// The mark beside a message.
pub fn mark(mark: El) -> El {
    if !Motion::get().sliding_chat {
        return mark;
    }
    let way = Transition::offset(BESIDE, 0.0).combined(Transition::opacity());
    let motion = curve(MARK, EVEN);
    mark.transition(way).transition_motion(motion, motion)
}

/// A button at a corner of a message fades in and out.
pub fn at_corner(button: El) -> El {
    if !Motion::get().sliding_chat {
        return button;
    }
    let motion = curve(COMING, EVEN);
    button
        .transition(Transition::opacity())
        .transition_motion(motion, motion)
}

/// What is behind the one to react gets larger by and by.
pub fn opening(button: El) -> El {
    let motion = if Motion::get().sliding_chat {
        curve(OPENING, OUT)
    } else {
        Anim::INSTANT
    };
    button.reflow_motion(motion).scale_motion(motion)
}

/// What is on that when it is open is seen by and by then, from its end on.
pub fn opened(list: El, opens_up: bool) -> El {
    if !Motion::get().sliding_chat {
        return list;
    }
    let from = if opens_up { Edge::Bottom } else { Edge::Top };
    let motion = curve(OPENING, OUT);
    list.transition(Transition::reveal(from))
        .transition_motion(motion, motion)
}

/// A message that is `by` beside its place, as it makes room for marks.
pub fn aside(bubble: El, by: f32) -> El {
    let motion = if Motion::get().sliding_chat {
        curve(MARK, EVEN)
    } else {
        Anim::INSTANT
    };
    // Not in the layout: that of rows which aren't always there can't move by and by
    bubble.offset(-by, 0.0).offset_motion(motion)
}
