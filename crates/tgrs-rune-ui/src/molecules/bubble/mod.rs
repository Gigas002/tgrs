//! Message bubbles: as wide as what is in them, at the left or the right.

use rune::{Color, El, Shape, canvas, col, el, row};

use crate::{
    atoms::{button::pressable, ripple::ripple},
    tokens::{Control, NightPalette as P, Size, Style},
};

/// What shows who the last bubble of a group is from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tail {
    /// A sharper corner.
    Corner,
    /// A curved tip beside it.
    Curve,
}

/// What a bubble looks like.
#[derive(Debug, Clone, Copy)]
pub struct Bubble {
    /// The user's own: at the right.
    pub outgoing: bool,
    /// Nothing around what is in it, for stickers.
    pub bare: bool,
    /// A picture is over all of it, from edge to edge.
    pub covered: bool,
    /// Continues a message group from the same sender.
    pub grouped: bool,
    /// Last message of its group.
    pub last_in_group: bool,
    /// Buttons are under it.
    pub over_buttons: bool,
    /// What the last bubble of a group has, if any.
    pub tail: Option<Tail>,
    /// The widest it gets.
    pub max_width: f32,
}

/// Around what is in a bubble: at its sides, and over and under it.
fn padding(outgoing: bool) -> [f32; 2] {
    let own = Control::bubble(outgoing).style().padding;
    own.unwrap_or_else(|| [Size::bubble_x(), Size::bubble_y()])
}

impl Bubble {
    /// The widest that what is in it gets.
    pub fn content_width(&self) -> f32 {
        (self.max_width - self.padding()[0] * 2.0).max(1.0)
    }

    /// Around what is in it: at its sides, and over and under it.
    pub fn padding(&self) -> [f32; 2] {
        padding(self.outgoing)
    }

    /// The tail it has, if any.
    fn shown_tail(&self) -> Option<Tail> {
        let tip = |tail: &Tail| !self.covered || *tail != Tail::Curve;
        let last = self.last_in_group && !self.over_buttons;
        self.tail.filter(|_| last).filter(tip)
    }

    /// How round its corners are, and those of the messages of a group beside each other.
    fn radii(&self) -> [f32; 2] {
        let style = Control::bubble(self.outgoing).style();
        let radius = style.radius.unwrap_or_else(Size::bubble_radius);
        [radius, radius.min(Size::bubble_tail())]
    }

    /// How round the lower corners of the buttons under it are, the left one first.
    pub fn corners_of_buttons(&self) -> [f32; 2] {
        let [radius, small] = self.radii();
        match (self.last_in_group, self.outgoing) {
            (true, _) => [radius; 2],
            (false, true) => [radius, small],
            (false, false) => [small, radius],
        }
    }

    /// How round its corners are, from the top left on.
    pub fn corners(&self) -> [f32; 4] {
        let [radius, small] = self.radii();
        if self.over_buttons {
            let above = Self {
                over_buttons: false,
                ..*self
            };
            let [left, right, ..] = above.corners();
            return [left, right, small, small];
        }
        let above = if self.grouped { small } else { radius };
        let below = match (self.last_in_group, self.shown_tail()) {
            (true, None) => radius,
            (true, Some(Tail::Curve)) => 0.0,
            (true, Some(Tail::Corner)) | (false, _) => small,
        };
        if self.outgoing {
            [radius, above, below, radius]
        } else {
            [above, radius, radius, below]
        }
    }
}

/// Width and height of a curved tip.
const TIP: [f32; 2] = [6.0, 10.0];

/// The curved tip of a bubble filled with `fill`, at its bottom.
fn tip(outgoing: bool, fill: Color) -> El {
    let [width, height] = TIP;
    let curve = if outgoing {
        "M0 0C.4 4.2 2 7.2 5.7 8.8 6.3 9.1 6.1 10 5.4 10H0z"
    } else {
        "M6 0C5.6 4.2 4 7.2 .3 8.8-.3 9.1-.1 10 .6 10H6z"
    };
    let tip = canvas(Shape::new().fill_svg(curve, fill)).size(width, height);
    let [left, right] = if outgoing {
        [None, Some(-width)]
    } else {
        [Some(-width), None]
    };
    tip.a11y_hidden().pin(left, None, right, Some(0.0))
}

/// `content` under each other in `bubble`, to put in a row.
pub fn bubble(bubble: Bubble, content: impl IntoIterator<Item = El>) -> El {
    let column = col().max_w(bubble.max_width).shrink().gap(Size::part_gap());
    if bubble.bare {
        let space = if bubble.covered { 0.0 } else { 2.0 };
        return column.padding(space).children(content);
    }
    let style = Control::bubble(bubble.outgoing).style();
    let fill = if bubble.outgoing {
        P::bubble_out()
    } else {
        P::bubble_in()
    };
    let [x, y] = bubble.padding();
    let column = column.px(x).py(y);
    if bubble.covered {
        return column.children(content);
    }
    let column = column.fill(fill);
    // A bubble isn't something to press
    let still = Style {
        hover: None,
        ..style
    };
    let tip = (bubble.shown_tail() == Some(Tail::Curve)).then(|| {
        let fill = style.background.unwrap_or(fill);
        tip(bubble.outgoing, fill).key("tail")
    });
    let column = still.on(column).corners(bubble.corners());
    column.children(content).children(tip)
}

/// What is behind something quoted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Behind {
    /// The same color everywhere.
    Plain,
    /// A shade of its bar.
    Bar,
    /// What it is on, a panel of its own.
    Panel,
}

/// Something quoted: `content` beside a bar of the color `bar`, on this background. It is
/// hovered and pressed as one.
pub fn quote(clickable: bool, bar: Color, behind: Behind, content: El) -> El {
    let content = content
        .shrink()
        .grow(1.0)
        .pl(Size::quote_left())
        .pr(Size::quote_right())
        .pt(Size::quote_top())
        .pb(Size::quote_bottom());
    let quote = row().shrink().radius(Size::quote_radius());
    let quote = if clickable {
        let wave = match behind {
            Behind::Plain => P::ripple(),
            Behind::Bar => bar.alpha(0.12),
            Behind::Panel => bar.alpha(0.06),
        };
        ripple(quote, wave, Size::quote_radius())
    } else {
        quote
    };
    let edge = el().w(Size::quote_bar()).fill(bar.alpha(0.9));
    let quote = match behind {
        Behind::Plain => {
            let line = el().w(Size::quote_bar()).radius(1.0).fill(bar);
            quote.fill(P::reply_bg()).child(line)
        }
        Behind::Bar => {
            let quote = quote.fill(bar.alpha(0.12));
            quote.clip_rounded(Size::quote_radius()).child(edge)
        }
        Behind::Panel => quote.clip_rounded(Size::quote_radius()).child(edge),
    };
    let quote = if behind == Behind::Panel {
        quote
    } else {
        quote.my(Size::quote_margin())
    };
    let quote = quote.child(content);
    if clickable {
        let hovered = match behind {
            Behind::Plain => P::surface_elevated(),
            Behind::Bar => bar.alpha(0.18),
            Behind::Panel => bar.alpha(0.06),
        };
        pressable(quote).hover_fill(hovered)
    } else {
        quote
    }
}

#[cfg(test)]
mod tests;
