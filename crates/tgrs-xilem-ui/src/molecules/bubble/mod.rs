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
    /// Buttons are under it.
    pub over_buttons: bool,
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
        let last = self.last_in_group && !self.over_buttons;
        self.tail.filter(|_| last).filter(tip)
    }

    /// How round its corners are, and those of the messages of a group beside each other.
    fn radii(&self, theme: &Theme) -> [f64; 2] {
        let style = theme.controls.bubble(self.outgoing);
        let radius = style.radius.unwrap_or(theme.spacing.bubble_radius);
        [radius, radius.min(theme.spacing.bubble_tail)]
    }

    /// How round the lower corners of the buttons under it are, the left one first.
    pub fn corners_of_buttons(&self, theme: &Theme) -> [f64; 2] {
        let [radius, small] = self.radii(theme);
        match (self.last_in_group, self.outgoing) {
            (true, _) => [radius; 2],
            (false, true) => [radius, small],
            (false, false) => [small, radius],
        }
    }

    /// How round its corners are, from the top left one clockwise.
    pub fn corners(&self, theme: &Theme) -> [f64; 4] {
        let [radius, small] = self.radii(theme);
        if self.over_buttons {
            let above = Self {
                over_buttons: false,
                ..*self
            };
            let [left, right, ..] = above.corners(theme);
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
        // Between the pictures of an album is what is behind the messages
        let (fill, border) = if look.covered {
            (Color::TRANSPARENT, (0.0, Color::TRANSPARENT))
        } else {
            (style.background.unwrap_or(fill), style.line(&palette))
        };
        let tip = if look.outgoing { Tip::Right } else { Tip::Left };
        let shape = Shape {
            max_width: look.max_width,
            corners: look.corners(&theme),
            background: fill,
            border,
            tip: (look.shown_tail() == Some(Tail::Curve)).then_some(tip),
        };
        (shape, look.padding(&theme).map(|side| side + border.0))
    };
    bubble(shape, content.padding(sides(padding)))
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

/// Something quoted: `content` beside a bar of the color `bar`, on this background, as wide as
/// what it is in. A press on it does `on_press`, if there is that.
pub fn quote<State, F>(
    content: impl WidgetView<State>,
    bar: Color,
    behind: Behind,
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
    let shades = |parts: [f32; 2]| {
        let shades = parts.map(|part| bar.multiply_alpha(part));
        (shades, bar.multiply_alpha(0.9))
    };
    let (colors, color) = match behind {
        Behind::Plain => ([palette.reply_bg, palette.surface_elevated], bar),
        Behind::Bar => shades([0.12, 0.18]),
        Behind::Panel => shades([0.0, 0.06]),
    };
    let wave = match behind {
        Behind::Plain => palette.ripple,
        Behind::Bar => bar.multiply_alpha(0.12),
        Behind::Panel => bar.multiply_alpha(0.06),
    };
    let fill = Fill {
        colors,
        corners: [sizes.quote_radius; 4],
        bar: Some(Bar {
            width: sizes.quote_bar,
            color,
            is_edge: behind != Behind::Plain,
        }),
        ripple: theme.ripple(wave),
    };
    let margin = if behind == Behind::Panel {
        0.0
    } else {
        sizes.quote_margin
    };
    let quoted: Box<AnyWidgetView<State>> = pressable(content, fill, on_press).boxed();
    Item::new(Place::Whole, quoted).around(Insets::new(0.0, margin, 0.0, margin))
}
