//! Reactions to a message, as pills in its colors.

use rune::{Color, El, el, row};

use super::{
    button::pressable,
    label::{strong, text},
    ripple::ripple,
};
use crate::{
    icons::icon,
    tokens::{NightPalette as P, Size, Typeface},
};

/// A reaction to a message.
#[derive(Debug, Clone, Copy)]
pub struct Reaction<'a> {
    /// The SVG drawn in place of the emoji.
    pub icon: Option<&'static str>,
    /// What it is.
    pub emoji: &'a str,
    /// How many people chose it.
    pub count: i32,
    /// The user did.
    pub chosen: bool,
    /// The message is the user's own.
    pub outgoing: bool,
}

/// How large an emoji's letter is that fills a space 1 wide.
const EMOJI: f32 = 0.84;

/// Behind `reaction`, and of what it says.
fn colors(reaction: &Reaction<'_>) -> (Color, Color) {
    match (reaction.outgoing, reaction.chosen) {
        (false, false) => (P::reaction_in(), P::reaction_in_text()),
        (false, true) => (P::reaction_in_chosen(), P::reaction_chosen_text()),
        (true, false) => (P::reaction_out(), P::reaction_out_text()),
        (true, true) => (P::reaction_out_chosen(), P::reaction_chosen_text()),
    }
}

/// `reaction` as a pill, to give a press handler to.
pub fn reaction(reaction: &Reaction<'_>) -> El {
    let (fill, color) = colors(reaction);
    let size = Size::reaction_image();
    let image = match reaction.icon {
        Some(path) => icon(path, size, color),
        None => el()
            .size(size, size)
            .center()
            .child(text(reaction.emoji, size * EMOJI, color)),
    };
    let count = reaction.count.to_string();
    let pill = row()
        .h(Size::reaction_height())
        .pl(Size::reaction_left())
        .pr(Size::reaction_right())
        .gap(Size::reaction_image_gap())
        .radius(Size::reaction_height() / 2.0)
        .shrink_by(0.0)
        .items_center();
    let pill = pressable(pill)
        .label(format!("{} {count}", reaction.emoji))
        .a11y_selected(reaction.chosen)
        .fill(fill);
    ripple(pill, color.alpha(0.1), Size::reaction_height() / 2.0)
        .child(image)
        .child(strong(count, Typeface::scaled(13.0, 18.0), color))
}

#[cfg(test)]
mod tests;
