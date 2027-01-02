//! A notice that floats over the window for a while.

use std::time::Duration;

use gpui::{BoxShadow, Div, SharedString, div, point, prelude::*, px};

use crate::tokens::{Face, Lettered, NightPalette as P, Size, text_line};

/// The widest it gets.
const WIDTH: f32 = 480.0;
/// How long it needs to come, and to go, if it fades.
pub const FADE: [Duration; 2] = [Duration::from_millis(200), Duration::from_secs(1)];

/// `words` over whatever is behind them; `failed` if they tell what went wrong.
pub fn notice(words: impl Into<SharedString>, failed: bool) -> Div {
    let (fill, color) = if failed {
        (P::toast_error(), P::toast_error_text())
    } else {
        (P::toast(), P::toast_text())
    };
    let shadow = BoxShadow {
        color: P::toast_shadow().into(),
        offset: point(px(0.0), px(2.0)),
        blur_radius: px(12.0),
        spread_radius: px(0.0),
        inset: false,
    };
    div()
        .max_w(px(WIDTH))
        .px(Size::toast_x())
        .py(Size::toast_y())
        .rounded(Size::toast_radius())
        .bg(fill)
        .border_1()
        .border_color(P::toast_border())
        .shadow(vec![shadow])
        .line_height(text_line())
        .face(Face::from(Size::small()))
        .text_color(color)
        .child(words.into())
}
