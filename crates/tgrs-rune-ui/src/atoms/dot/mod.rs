//! A dot after how long a voice or round video message is: nobody has played it.

use rune::{Color, El, el, row};

/// How large it is.
const SIZE: f32 = 7.0;
/// How far it is from the words.
const SKIP: f32 = 5.0;
/// How far its middle is under that of the words, twice.
const DOWN: f32 = 1.0;

/// `words`, and a dot of this color after them, if there is one.
pub fn with_dot(words: El, dot: Option<Color>) -> El {
    let Some(color) = dot else { return words };
    let dot = el().size(SIZE, SIZE).shrink_by(0.0).mt(DOWN);
    let dot = dot.radius(SIZE / 2.0).fill(color).key("unheard");
    row().items_center().gap(SKIP).child(words).child(dot)
}
