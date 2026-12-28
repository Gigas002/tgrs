//! What the theme changes about the look of each kind of control.

use std::cell::Cell;

use egui::{Color32, Stroke, Vec2};

use super::NightPalette as P;

#[cfg(test)]
mod tests;

/// What a theme sets for a control; `None` for the control's own.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Style {
    /// How round its corners are.
    pub radius: Option<f32>,
    /// Around what is in it: at its sides, and over and under it.
    pub padding: Option<Vec2>,
    /// Behind it.
    pub background: Option<Color32>,
    /// Its text or icon.
    pub foreground: Option<Color32>,
    /// Behind it, under the pointer.
    pub hover: Option<Color32>,
    /// Its border.
    pub border: Option<Color32>,
    /// How thick the border is.
    pub border_width: Option<f32>,
}

impl Style {
    /// Nothing changed.
    const NONE: Self = Self {
        radius: None,
        padding: None,
        background: None,
        foreground: None,
        hover: None,
        border: None,
        border_width: None,
    };

    /// Its border; none if neither its color nor its width is set.
    pub fn stroke(&self) -> Stroke {
        match (self.border, self.border_width) {
            (None, None) => Stroke::NONE,
            (color, width) => Stroke::new(
                width.unwrap_or(1.0),
                color.unwrap_or_else(P::popover_border),
            ),
        }
    }

    /// Only its shape, for a control whose colors say something.
    #[must_use]
    pub const fn shape(self) -> Self {
        Self {
            background: None,
            foreground: None,
            hover: None,
            ..self
        }
    }
}

macro_rules! controls {
    ($($(#[$doc:meta])* $control:ident = $name:literal,)*) => {
        /// A kind of control.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Control {
            $($(#[$doc])* $control,)*
        }

        /// The kinds' names.
        const NAMES: &[&str] = &[$($name,)*];
    };
}

controls! {
    /// A button with a text.
    Button = "button",
    /// A button with an icon.
    IconButton = "icon_button",
    /// A small button of a group.
    Chip = "chip",
    /// A tab of a bar.
    Tab = "tab",
    /// A text box.
    Input = "input",
    /// A message of someone else.
    BubbleIn = "bubble_in",
    /// A message of the user's own.
    BubbleOut = "bubble_out",
    /// An unread count.
    Badge = "badge",
    /// A chat in the chat list.
    ChatRow = "chat_row",
    /// Menus and popovers.
    Menu = "menu",
}

thread_local! {
    /// egui draws on one thread.
    static STYLES: Cell<[Style; NAMES.len()]> = const { Cell::new([Style::NONE; NAMES.len()]) };
}

impl Control {
    /// Takes every style from `style`, which knows them by the control's name. What is drawn
    /// afterwards on the same thread has them.
    pub fn install(style: impl Fn(&str) -> Style) {
        STYLES.set(std::array::from_fn(|at| style(NAMES[at])));
    }

    /// A message, the user's own if `outgoing`.
    pub const fn bubble(outgoing: bool) -> Self {
        if outgoing {
            Self::BubbleOut
        } else {
            Self::BubbleIn
        }
    }

    /// What the theme sets for it.
    pub fn style(self) -> Style {
        STYLES.get()[self as usize]
    }
}
