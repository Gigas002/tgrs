//! What to do, one after the other.

use gpui::{Div, FontWeight, div, prelude::*, px};

use crate::tokens::{Lettered, NightPalette as P, Typeface};

/// Where the words begin: the number is before that.
const INDENT: f32 = 20.0;

/// `steps`, each with its number before it.
pub fn numbered_steps<'a>(steps: impl IntoIterator<Item = &'a str>) -> Div {
    let font = Typeface::scaled(13.0, 18.0);
    let step = |(at, words): (usize, &'a str)| {
        let number = div()
            .w(px(INDENT))
            .flex_shrink_0()
            // Between them is a space
            .pr(font.size * 0.26)
            .text_right()
            .child(format!("{}.", at + 1))
            .font_weight(FontWeight::SEMIBOLD);
        let words = div().flex_1().min_w_0().child(words.to_owned());
        div().pt(px(8.0)).flex().child(number).child(words)
    };
    let steps = steps.into_iter().enumerate();
    div()
        .w_full()
        .face(font.clone())
        .text_color(P::text_primary())
        .children(steps.map(step))
}
