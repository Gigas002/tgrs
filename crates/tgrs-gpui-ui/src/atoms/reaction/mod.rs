//! Reactions to a message, as pills in its colors.

use gpui::{Div, ElementId, Rgba, Role, SharedString, Stateful, div, prelude::*};

use super::{button::icon, label::text};
use crate::tokens::{Face, NightPalette as P, Size, Typeface};

/// A reaction to a message.
#[derive(Debug, Clone)]
pub struct Reaction {
    /// The SVG drawn in place of the emoji.
    pub icon: Option<&'static str>,
    /// What it is.
    pub emoji: SharedString,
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
fn colors(reaction: &Reaction) -> (Rgba, Rgba) {
    match (reaction.outgoing, reaction.chosen) {
        (false, false) => (P::reaction_in(), P::reaction_in_text()),
        (false, true) => (P::reaction_in_chosen(), P::reaction_chosen_text()),
        (true, false) => (P::reaction_out(), P::reaction_out_text()),
        (true, true) => (P::reaction_out_chosen(), P::reaction_chosen_text()),
    }
}

/// `reaction` as a pill, to give a press handler to.
pub fn reaction(id: impl Into<ElementId>, reaction: &Reaction) -> Stateful<Div> {
    let (fill, color) = colors(reaction);
    let size = Size::reaction_image();
    let image = match reaction.icon {
        Some(path) => icon(path, size.into(), color).into_any_element(),
        None => {
            let letter = Face {
                line_height: Some(size),
                ..Face::from(size * EMOJI)
            };
            let space = div().size(size).flex().flex_shrink_0().justify_center();
            let letter = text(reaction.emoji.clone(), letter, color);
            space.child(letter).into_any_element()
        }
    };
    let count = reaction.count.to_string();
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(format!("{} {count}", reaction.emoji))
        .flex()
        .flex_shrink_0()
        .items_center()
        .h(Size::reaction_height())
        .pl(Size::reaction_left())
        .pr(Size::reaction_right())
        .gap(Size::reaction_image_gap())
        .rounded(Size::reaction_height() / 2.0)
        .cursor_pointer()
        .bg(fill)
        .child(image)
        .child(text(count, Typeface::scaled(13.0, 18.0).bold(), color))
}
