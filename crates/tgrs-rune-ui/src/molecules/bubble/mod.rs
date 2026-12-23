//! Message bubbles: as wide as what is in them, at the left or the right.

use rune::{El, col, el, row};

use crate::{atoms::button::pressable, tokens::NightPalette as P};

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

/// `content` under each other in `bubble`, to put in a row.
pub fn bubble(bubble: Bubble, content: impl IntoIterator<Item = El>) -> El {
    let column = col().max_w(bubble.max_width).shrink().gap(3.0);
    let column = if bubble.bare {
        column.padding(2.0)
    } else if bubble.outgoing {
        let corners = [12.0, 12.0, 4.0, 12.0];
        column
            .px(12.0)
            .py(7.0)
            .fill(P::bubble_out())
            .corners(corners)
    } else {
        let corners = [12.0, 12.0, 12.0, 4.0];
        column
            .px(12.0)
            .py(7.0)
            .fill(P::bubble_in())
            .corners(corners)
    };
    column.children(content)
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
