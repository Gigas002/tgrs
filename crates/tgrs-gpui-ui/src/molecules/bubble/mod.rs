//! Message bubbles: as wide as what is in them, at the left or the right.

use gpui::{
    AnyElement, ContentMask, Div, ElementId, Pixels, Rgba, Stateful, Svg, canvas, div, fill,
    prelude::*, px, svg,
};

use crate::{
    atoms::ripple::ripple,
    tokens::{Control, NightPalette as P, Outlined, Size, faded},
};

#[cfg(test)]
mod tests;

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
    /// A picture is over all of it, and nothing else in it.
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
    pub max_width: Pixels,
}

impl Bubble {
    /// The widest that what is in it gets.
    pub fn content_width(&self) -> Pixels {
        (self.max_width - self.padding()[0] * 2.0).max(px(1.0))
    }

    /// Around what is in it: at its sides, and over and under it.
    pub fn padding(&self) -> [Pixels; 2] {
        let own = Control::bubble(self.outgoing).style().padding;
        own.unwrap_or_else(|| [Size::bubble_x(), Size::bubble_y()])
    }

    /// The tail it has, if any.
    fn shown_tail(&self) -> Option<Tail> {
        let tip = |tail: &Tail| !self.covered || *tail != Tail::Curve;
        let last = self.last_in_group && !self.over_buttons;
        self.tail.filter(|_| last).filter(tip)
    }

    /// How round its corners are, and those of the messages of a group beside each other.
    fn radii(&self) -> [Pixels; 2] {
        let style = Control::bubble(self.outgoing).style();
        let radius = style.radius.unwrap_or_else(Size::bubble_radius);
        [radius, radius.min(Size::bubble_tail())]
    }

    /// How round the lower corners of the buttons under it are, the left one first.
    pub fn corners_of_buttons(&self) -> [Pixels; 2] {
        let [radius, small] = self.radii();
        match (self.last_in_group, self.outgoing) {
            (true, _) => [radius; 2],
            (false, true) => [radius, small],
            (false, false) => [small, radius],
        }
    }

    /// How round its corners are, from the top left on.
    pub fn corners(&self) -> [Pixels; 4] {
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
            (true, Some(Tail::Curve)) => px(0.0),
            (true, Some(Tail::Corner)) | (false, _) => small,
        };
        if self.outgoing {
            [radius, above, below, radius]
        } else {
            [above, radius, radius, below]
        }
    }
}

/// `element` with these corners, from the top left on.
pub(crate) fn cornered<T: Styled>(element: T, corners: [Pixels; 4]) -> T {
    let [top_left, top_right, bottom_right, bottom_left] = corners;
    element
        .rounded_tl(top_left)
        .rounded_tr(top_right)
        .rounded_br(bottom_right)
        .rounded_bl(bottom_left)
}

/// The curved tip of a bubble filled with `fill`, at its bottom.
fn tip(outgoing: bool, fill: Rgba) -> Svg {
    /// Width and height.
    const TIP: [Pixels; 2] = [px(6.0), px(10.0)];
    const RIGHT: &str = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 6 10'>\
        <path d='M0 0C.4 4.2 2 7.2 5.7 8.8 6.3 9.1 6.1 10 5.4 10H0z'/></svg>";
    const LEFT: &str = "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 6 10'>\
        <path d='M6 0C5.6 4.2 4 7.2 .3 8.8-.3 9.1-.1 10 .6 10H6z'/></svg>";

    let [width, height] = TIP;
    let drawing = if outgoing { RIGHT } else { LEFT };
    let tip = svg().data(drawing.as_bytes()).absolute().bottom_0();
    let tip = tip.w(width).h(height).text_color(fill);
    if outgoing {
        tip.right(-width)
    } else {
        tip.left(-width)
    }
}

/// `content` under each other in `bubble`, to put in a row.
pub fn bubble(bubble: Bubble, content: impl IntoIterator<Item = AnyElement>) -> Div {
    let column = div()
        .relative()
        .min_w_0()
        .max_w(bubble.max_width)
        .flex()
        .flex_col()
        .gap(Size::part_gap());
    if bubble.bare {
        let space = if bubble.covered { 0.0 } else { 2.0 };
        return column.p(px(space)).children(content);
    }
    let [x, y] = bubble.padding();
    let column = column.px(x).py(y);
    if bubble.covered {
        return column.children(content);
    }
    let style = Control::bubble(bubble.outgoing).style();
    let fill = style.background.unwrap_or_else(|| {
        if bubble.outgoing {
            P::bubble_out()
        } else {
            P::bubble_in()
        }
    });
    let tip = (bubble.shown_tail() == Some(Tail::Curve)).then(|| tip(bubble.outgoing, fill));
    cornered(column, bubble.corners())
        .bg(fill)
        .outlined(&style)
        .children(content)
        .children(tip)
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
pub fn quote(
    id: impl Into<ElementId>,
    clickable: bool,
    bar: Rgba,
    behind: Behind,
    content: Div,
) -> Stateful<Div> {
    let radius = Size::quote_radius();
    let content = content
        .flex_1()
        .min_w_0()
        .pl(Size::quote_left())
        .pr(Size::quote_right())
        .pt(Size::quote_top())
        .pb(Size::quote_bottom());
    let wave = match behind {
        Behind::Plain => P::ripple(),
        Behind::Bar => faded(bar, 0.12),
        Behind::Panel => faded(bar, 0.06),
    };
    let waves = clickable.then(|| ripple(wave, radius)).flatten();
    let quote = div().id(id).flex().rounded(radius).children(waves);
    let margin = Size::quote_margin();
    let (quote, hovered) = match behind {
        Behind::Plain => {
            let line = div().w(Size::quote_bar()).flex_shrink_0();
            let quote = quote.my(margin).bg(P::reply_bg());
            let quote = quote.child(line.rounded(px(1.0)).bg(bar));
            (quote, P::surface_elevated())
        }
        Behind::Bar => {
            let quote = quote.my(margin).bg(faded(bar, 0.12));
            (quote.child(edge(faded(bar, 0.9))), faded(bar, 0.18))
        }
        Behind::Panel => (quote.child(edge(faded(bar, 0.9))), faded(bar, 0.06)),
    };
    let quote = quote.child(content);
    if clickable {
        quote.cursor_pointer().hover(move |quote| quote.bg(hovered))
    } else {
        quote
    }
}

/// The bar of a quote as the part of it at its left edge: as round as the quote is there.
fn edge(color: Rgba) -> Div {
    let (width, radius) = (Size::quote_bar(), Size::quote_radius());
    let bar = canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            // A narrow rectangle can't have such corners: this is a part of a wide one
            let mut whole = bounds;
            whole.size.width = bounds.size.width + radius * 2.0;
            let mask = ContentMask { bounds };
            window.with_content_mask(Some(mask), |window| {
                window.paint_quad(fill(whole, color).corner_radii(radius));
            });
        },
    );
    div().w(width).flex_shrink_0().child(bar.size_full())
}
