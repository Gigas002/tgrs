//! What to do, one after the other.

use rune::{El, col, row};

use crate::{
    atoms::label::{paragraph, strong},
    tokens::{NightPalette as P, Typeface},
};

/// Where the words begin: the number is before that.
const INDENT: f32 = 20.0;

/// `steps`, each with its number before it.
pub fn numbered_steps<'a>(steps: impl IntoIterator<Item = &'a str>) -> El {
    let font = Typeface::scaled(13.0, 18.0);
    let step = |(at, words): (usize, &'a str)| {
        let number = strong(format!("{}.", at + 1), font, P::text_primary());
        // Between them is a space
        let before = row()
            .w(INDENT)
            .shrink_by(0.0)
            .pr(font.size * 0.26)
            .justify_end();
        row()
            .w_full()
            .pt(8.0)
            .child(before.child(number))
            .child(paragraph(words, font, P::text_primary()))
    };
    let steps = steps.into_iter().enumerate();
    col().w_full().children(steps.map(step))
}
