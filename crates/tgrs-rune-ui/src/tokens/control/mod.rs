//! What the theme changes about the look of each kind of control.

use std::cell::Cell;

use rune::{Color, El};

use super::NightPalette as P;

#[cfg(test)]
mod tests;

/// What a theme sets for a control; `None` for the control's own.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Style {
    /// How round its corners are.
    pub radius: Option<f32>,
    /// Around what is in it: at its sides, and over and under it.
    pub padding: Option<[f32; 2]>,
    /// Behind it.
    pub background: Option<Color>,
    /// Its text or icon.
    pub foreground: Option<Color>,
    /// Behind it, under the pointer.
    pub hover: Option<Color>,
    /// Its border.
    pub border: Option<Color>,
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

    /// The width and the color of its border; none if neither is set.
    pub fn line(&self) -> Option<(f32, Color)> {
        if self.border.is_none() && self.border_width.is_none() {
            return None;
        }
        let color = self.border.unwrap_or_else(P::popover_border);
        Some((self.border_width.unwrap_or(1.0), color))
    }

    /// `element`, which has the control's own look, with what this sets. What is in it gets
    /// the `foreground` from who draws it.
    pub fn on(&self, element: El) -> El {
        let mut element = element;
        if let Some([x, y]) = self.padding {
            element = element.px(x).py(y);
        }
        if let Some(radius) = self.radius {
            element = element.radius(radius);
        }
        if let Some(color) = self.background {
            element = element.fill(color);
        }
        if let Some(color) = self.hover {
            element = element.hover_fill(color);
        }
        match self.line() {
            Some((width, color)) => element.border(width, color),
            None => element,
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
    /// Rune builds what it draws on one thread.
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

    /// What the theme sets for it; without its colors if the control's own ones are
    /// `telling` something.
    pub fn style_unless(self, telling: bool) -> Style {
        let style = self.style();
        if telling { style.shape() } else { style }
    }

    /// What the theme sets for it; without its colors for a selected message, which has others.
    pub fn style(self) -> Style {
        let style = STYLES.get()[self as usize];
        let bubble = matches!(self, Self::BubbleIn | Self::BubbleOut);
        if bubble && P::is_selected() {
            style.shape()
        } else {
            style
        }
    }
}
