//! Message bubbles, and what is quoted in them.

use xilem::{
    AnyWidgetView, Color, WidgetView,
    masonry::{kurbo::Insets, layout::Length, properties::Padding},
    style::Style,
    view::sized_box,
};

use crate::{
    arrange::{Item, Place, column},
    atoms::pressable::{Bar, Fill, pressable},
    bubble::{Shape, Tip, bubble},
    tokens::{Theme, sides},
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
    /// What the last bubble of a group has, if any.
    pub tail: Option<Tail>,
    /// The widest it gets.
    pub max_width: f64,
}

impl Bubble {
    /// The widest that what is in it gets.
    pub fn content_width(&self, theme: &Theme) -> f64 {
        (self.max_width - self.padding(theme)[0] * 2.0).max(1.0)
    }

    /// Around what is in it: at its sides, and over and under it.
    pub fn padding(&self, theme: &Theme) -> [f64; 2] {
        let own = theme.controls.bubble(self.outgoing).padding;
        own.unwrap_or([theme.spacing.bubble_x, theme.spacing.bubble_y])
    }

    /// The tail it has, if any.
    fn shown_tail(&self) -> Option<Tail> {
        let tip = |tail: &Tail| !self.covered || *tail != Tail::Curve;
        self.tail.filter(|_| self.last_in_group).filter(tip)
    }

    /// How round its corners are, from the top left one clockwise.
    pub fn corners(&self, theme: &Theme) -> [f64; 4] {
        let style = theme.controls.bubble(self.outgoing);
        let radius = style.radius.unwrap_or(theme.spacing.bubble_radius);
        let small = radius.min(theme.spacing.bubble_tail);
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

/// `content` under each other in a bubble with this `look`.
pub fn message_bubble<State: 'static>(
    look: Bubble,
    content: Vec<Item<State>>,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    let palette = theme.palette;
    let content = column(theme.spacing.part_gap, content);
    let style = theme.controls.bubble(look.outgoing);
    let (shape, padding) = if look.bare {
        let shape = Shape {
            max_width: look.max_width,
            corners: [0.0; 4],
            background: Color::TRANSPARENT,
            border: (0.0, Color::TRANSPARENT),
            tip: None,
        };
        (shape, [if look.covered { 0.0 } else { 2.0 }; 2])
    } else {
        let fill = if look.outgoing {
            palette.bubble_out
        } else {
            palette.bubble_in
        };
        let border = style.line(&palette);
        let tip = if look.outgoing { Tip::Right } else { Tip::Left };
        let shape = Shape {
            max_width: look.max_width,
            corners: look.corners(&theme),
            background: style.background.unwrap_or(fill),
            border,
            tip: (look.shown_tail() == Some(Tail::Curve)).then_some(tip),
        };
        (shape, look.padding(&theme).map(|side| side + border.0))
    };
    bubble(shape, content.padding(sides(padding)))
}

/// Something quoted in a bubble: `content` beside a bar of the color `bar`, on a darker
/// background, as wide as the bubble. With `colored`, that is a shade of the bar. A press on
/// it does `on_press`, if there is that.
pub fn quote<State, F>(
    content: impl WidgetView<State>,
    bar: Color,
    colored: bool,
    theme: Theme,
    on_press: Option<F>,
) -> Item<State>
where
    State: 'static,
    F: Fn(&mut State) + Send + Sync + 'static,
{
    let (palette, sizes) = (theme.palette, theme.spacing);
    let content = sized_box(content).padding(Padding {
        left: Length::px(sizes.quote_bar + sizes.quote_left),
        right: Length::px(sizes.quote_right),
        top: Length::px(sizes.quote_top),
        bottom: Length::px(sizes.quote_bottom),
    });
    let (colors, color) = if colored {
        let shades = [0.12, 0.18].map(|part| bar.multiply_alpha(part));
        (shades, bar.multiply_alpha(0.9))
    } else {
        ([palette.reply_bg, palette.surface_elevated], bar)
    };
    let fill = Fill {
        colors,
        radius: sizes.quote_radius,
        bar: Some(Bar {
            width: sizes.quote_bar,
            color,
            is_edge: colored,
        }),
    };
    let margin = sizes.quote_margin;
    let quoted: Box<AnyWidgetView<State>> = pressable(content, fill, on_press).boxed();
    Item::new(Place::Whole, quoted).around(Insets::new(0.0, margin, 0.0, margin))
}
