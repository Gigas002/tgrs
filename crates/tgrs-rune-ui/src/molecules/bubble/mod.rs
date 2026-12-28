//! Message bubbles: as wide as what is in them, at the left or the right.

use rune::{El, col, el, row};

use crate::{
    atoms::button::pressable,
    tokens::{Control, NightPalette as P, Style},
};

/// What a bubble looks like.
#[derive(Debug, Clone, Copy)]
pub struct Bubble {
    /// The user's own: at the right.
    pub outgoing: bool,
    /// Nothing around what is in it, for stickers.
    pub bare: bool,
    /// The widest it gets.
    pub max_width: f32,
}

/// Around what is in a bubble: at its sides, and over and under it.
fn padding(outgoing: bool) -> [f32; 2] {
    let own = Control::bubble(outgoing).style().padding;
    own.unwrap_or([12.0, 7.0])
}

impl Bubble {
    /// The widest that what is in it gets.
    pub fn content_width(&self) -> f32 {
        self.max_width - padding(self.outgoing)[0] * 2.0
    }
}

/// `content` under each other in `bubble`, to put in a row.
pub fn bubble(bubble: Bubble, content: impl IntoIterator<Item = El>) -> El {
    let column = col().max_w(bubble.max_width).shrink().gap(3.0);
    if bubble.bare {
        return column.padding(2.0).children(content);
    }
    let style = Control::bubble(bubble.outgoing).style();
    let radius = style.radius.unwrap_or(12.0);
    // One corner points to who wrote it
    let tail = radius.min(4.0);
    let (fill, corners) = if bubble.outgoing {
        (P::bubble_out(), [radius, radius, tail, radius])
    } else {
        (P::bubble_in(), [radius, radius, radius, tail])
    };
    let [x, y] = padding(bubble.outgoing);
    let column = column.px(x).py(y).fill(fill);
    // A bubble isn't something to press
    let still = Style {
        hover: None,
        ..style
    };
    still.on(column).corners(corners).children(content)
}

/// Something quoted in a bubble: `content` beside a bar, on a darker background. It is
/// hovered and pressed as one.
pub fn quote(clickable: bool, content: El) -> El {
    let bar = el().w(2.0).radius(1.0).fill(P::accent_text());
    let quote = row()
        .shrink()
        .radius(6.0)
        .fill(P::reply_bg())
        .child(bar)
        .child(content.shrink().grow(1.0).pl(7.0).pr(8.0).pt(3.0).pb(4.0));
    if clickable {
        pressable(quote).hover_fill(P::surface_elevated())
    } else {
        quote
    }
}
