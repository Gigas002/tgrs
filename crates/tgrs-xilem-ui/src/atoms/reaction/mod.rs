//! Reactions to a message: as small buttons, or as pills in its colors.

use xilem::{
    AnyWidgetView, Color, WidgetView,
    masonry::{
        layout::{Dim, Length, UnitPoint},
        properties::{Padding, types::CrossAxisAlignment},
    },
    style::Style,
    view::{flex_row, zstack},
};

use super::{
    line::{emoji_letter, line},
    pressable::{Fill, pressable},
    push_button::button,
};
use crate::{
    classes::ClassExt,
    icons::svg_icon,
    pointer_area::keep_clicks,
    tokens::{Face, Palette, Theme},
};

/// A reaction to a message.
#[derive(Debug, Clone)]
pub struct Reaction {
    /// The SVG drawn in place of the emoji.
    pub icon: Option<&'static str>,
    /// What it is.
    pub emoji: String,
    /// How many people chose it.
    pub count: i32,
    /// The user did.
    pub chosen: bool,
    /// The message is the user's own.
    pub outgoing: bool,
}

/// Behind `reaction`, and of what it says.
const fn colors(reaction: &Reaction, p: &Palette) -> (Color, Color) {
    match (reaction.outgoing, reaction.chosen) {
        (false, false) => (p.reaction_in, p.reaction_in_text),
        (false, true) => (p.reaction_in_chosen, p.reaction_chosen_text),
        (true, false) => (p.reaction_out, p.reaction_out_text),
        (true, true) => (p.reaction_out_chosen, p.reaction_chosen_text),
    }
}

/// `reaction` as a pill, which does `on_press`.
pub fn pill<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    reaction: &Reaction,
    theme: Theme,
    on_press: F,
) -> impl WidgetView<State> + use<State, F> {
    /// How large an emoji's letter is that fills a space 1 wide.
    const EMOJI: f64 = 0.84;

    let sizes = theme.spacing;
    let (fill, color) = colors(reaction, &theme.palette);
    let size = sizes.reaction_image;
    let image: Box<AnyWidgetView<State>> = match reaction.icon {
        Some(path) => svg_icon(path, color, size).boxed(),
        None => {
            let face = Face::new(None, (size * EMOJI) as f32, false);
            let face = face.in_lines(size as f32);
            emoji_letter(&reaction.emoji, face, color, Color::TRANSPARENT).boxed()
        }
    };
    let image = zstack((image,)).alignment(UnitPoint::CENTER);
    let count = reaction.count.to_string();
    let inside = flex_row((
        image.dims((Length::px(size), Length::px(size))),
        line(&count, theme.scaled(13.0, 18.0).bold(), color),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(sizes.reaction_image_gap))
    .padding(Padding {
        left: Length::px(sizes.reaction_left),
        right: Length::px(sizes.reaction_right),
        ..Padding::ZERO
    })
    .dims((Dim::MaxContent, Length::px(sizes.reaction_height)));
    let fill = Fill {
        colors: [fill; 2],
        corners: [sizes.reaction_height / 2.0; 4],
        bar: None,
        ripple: theme.ripple(color.multiply_alpha(0.1)),
    };
    pressable(inside, fill, Some(on_press))
}

/// `reaction` as a small button, which does `on_press`.
pub fn chip<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    reaction: &Reaction,
    theme: Theme,
    on_press: F,
) -> impl WidgetView<State> + use<State, F> {
    let color = theme.palette.text_primary;
    let words = match reaction.icon {
        Some(_) => reaction.count.to_string(),
        None => format!("{} {}", reaction.emoji, reaction.count),
    };
    let icon = reaction.icon.map(|path| svg_icon(path, color, 12.0));
    let face = Face::new(None, theme.typography.small, false);
    let inside = flex_row((icon, line(&words, face, color)))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(4.0))
        .width(Dim::MaxContent);
    let class = if reaction.chosen {
        "reaction-chosen"
    } else {
        "reaction"
    };
    keep_clicks(button(inside, on_press).with_class(class))
}
