//! A notice that floats over the window for a while.

use rune::{Curve, Easing, El, Transition, el};

use super::label::paragraph;
use crate::tokens::{Motion, NightPalette as P, Size};

/// The widest it gets.
const WIDTH: f32 = 480.0;
/// Seconds it needs to come, and to go, if it fades.
const FADE: (f32, f32) = (0.2, 1.0);

/// `words` over whatever is behind them; `failed` if they tell what went wrong.
pub fn notice(words: &str, failed: bool) -> El {
    let (fill, color) = if failed {
        (P::toast_error(), P::toast_error_text())
    } else {
        (P::toast(), P::toast_text())
    };
    let notice = el()
        .max_w(WIDTH)
        .shrink()
        .px(Size::toast_x())
        .py(Size::toast_y())
        .radius(Size::toast_radius())
        .fill(fill)
        .border(1.0, P::toast_border())
        .shadow(2.0, 12.0, P::toast_shadow())
        .child(paragraph(words, Size::small(), color));
    if !Motion::get().fading_notices {
        return notice;
    }
    let even = |seconds| Curve::tween(seconds, Easing::cubic(0.0, 0.0, 1.0, 1.0));
    notice
        .transition(Transition::opacity())
        .transition_opacity_motion(even(FADE.0), even(FADE.1))
}
