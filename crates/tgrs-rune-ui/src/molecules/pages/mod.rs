//! One page takes the place of another, as the steps of Telegram Desktop's `intro` do.

use rune::{Anim, Curve, Easing, El, Transition};

/// Seconds it takes.
const TURN: f32 = 0.2;
/// Width of what slides.
const WIDTH: f32 = 380.0;
/// How far under its place a page comes from when the cover over it goes.
const UNDER: f32 = 320.0;

/// How far under its place the main button of the page with the cover comes from.
const BUTTON: f32 = 200.0;

/// `easeOutCirc`, `easeInCirc` and an even one.
const OUT: Easing = Easing::cubic(0.0, 0.55, 0.45, 1.0);
const IN: Easing = Easing::cubic(0.55, 0.0, 1.0, 0.45);
const EVEN: Easing = Easing::cubic(0.0, 0.0, 1.0, 1.0);

/// How a page takes the place of the one before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    /// It comes from the right, and the other goes to the left.
    Ahead,
    /// The other way around.
    Back,
    /// The other had a cover: that goes up, and the page comes from under its place.
    Uncover,
    /// It has a cover, which comes down, and the other goes down.
    Cover,
}

impl Turn {
    /// How far from its place a page begins, and how far the other goes.
    const fn ways(self) -> [[f32; 2]; 2] {
        match self {
            Self::Ahead => [[WIDTH, 0.0], [-WIDTH, 0.0]],
            Self::Back => [[-WIDTH, 0.0], [WIDTH, 0.0]],
            Self::Uncover => [[0.0, UNDER], [0.0, BUTTON]],
            Self::Cover => [[0.0, BUTTON], [0.0, UNDER]],
        }
    }

    /// The curves of a page's way and of how it is seen, and the same for the other's.
    const fn curves(self) -> [[Easing; 2]; 2] {
        match self {
            Self::Ahead | Self::Back => [[OUT, IN], [IN, OUT]],
            Self::Uncover => [[EVEN; 2]; 2],
            Self::Cover => [[OUT; 2]; 2],
        }
    }
}

fn curve(easing: Easing) -> Anim {
    Curve::tween(TURN, easing).into()
}

/// `pages` holds nothing but the page that is shown, which is `page`: the one with the key it
/// has now came by `turn`, and the one before it goes accordingly.
pub fn turning(pages: El, page: El, turn: Turn) -> El {
    let [from, to] = turn.ways();
    let [[way, seen], [other_way, other_seen]] = turn.curves();
    let fade = |[x, y]: [f32; 2]| Transition::offset(x, y).combined(Transition::opacity());
    let page = page
        .transition(fade(from))
        .transition_motion(curve(way), curve(other_way))
        .transition_opacity_motion(curve(seen), curve(other_seen));
    pages
        .child_exit(fade(to))
        .child_exit_motion(curve(other_way))
        .child_exit_opacity_motion(curve(other_seen))
        .child(page)
}

/// A page's `cover`, `height` high, comes from over the window and goes there again.
pub fn covering(cover: El, height: f32) -> El {
    /// It is seen until it is gone.
    const LAST: f32 = 0.01;

    let over = Transition::offset(0.0, -height).fade_last(LAST);
    let motion = (curve(OUT), curve(EVEN));
    cover.transition(over).transition_motion(motion.0, motion.1)
}

/// `button`, which most pages have at the same place, stays there while they change.
pub fn staying(button: El, id: &str) -> El {
    button.matched(id).matched_motion(curve(OUT))
}
