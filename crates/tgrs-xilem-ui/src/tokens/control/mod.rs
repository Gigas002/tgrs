//! What the theme changes about the look of each kind of control.

use xilem::{
    Color, WidgetView,
    masonry::{layout::Length, properties::Padding},
    style::Style as _,
    view::sized_box,
};

use super::Palette;

#[cfg(test)]
mod tests;

/// What a theme sets for a control; `None` for the control's own.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Style {
    /// How round its corners are.
    pub radius: Option<f64>,
    /// Around what is in it: at its sides, and over and under it.
    pub padding: Option<[f64; 2]>,
    /// Behind it.
    pub background: Option<Color>,
    /// Its text or icon.
    pub foreground: Option<Color>,
    /// Behind it, under the pointer.
    pub hover: Option<Color>,
    /// Its border.
    pub border: Option<Color>,
    /// How thick the border is.
    pub border_width: Option<f64>,
}

impl Style {
    /// The width and the color of its border; no width if neither is set.
    pub fn line(&self, palette: &Palette) -> (f64, Color) {
        if self.border.is_none() && self.border_width.is_none() {
            return (0.0, Color::TRANSPARENT);
        }
        let color = self.border.unwrap_or(palette.popover_border);
        (self.border_width.unwrap_or(1.0), color)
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

    /// `view` with its corners, background and border, and its padding or `padding`.
    pub fn frame<State: 'static, V: WidgetView<State>>(
        &self,
        view: V,
        padding: [f64; 2],
        palette: &Palette,
    ) -> impl WidgetView<State> + use<State, V> {
        let (width, color) = self.line(palette);
        sized_box(view)
            .background_color(self.background.unwrap_or(Color::TRANSPARENT))
            .corner_radius(Length::px(self.radius.unwrap_or_default()))
            .border(color, Length::px(width))
            .padding(sides(self.padding.unwrap_or(padding)))
    }
}

/// The padding `x` at the sides, `y` over and under.
pub fn sides([x, y]: [f64; 2]) -> Padding {
    Padding::from_vh(Length::px(y), Length::px(x))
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
    /// Menus, and the picker.
    Menu = "menu",
}

/// What the theme sets for each control.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Controls([Style; NAMES.len()]);

impl Controls {
    /// Takes every style from `style`, which knows them by the control's name.
    pub fn new(style: impl Fn(&str) -> Style) -> Self {
        Self(std::array::from_fn(|at| style(NAMES[at])))
    }

    /// What the theme sets for `control`.
    pub const fn get(&self, control: Control) -> Style {
        self.0[control as usize]
    }

    /// What it sets for a message, the user's own if `outgoing`.
    pub const fn bubble(&self, outgoing: bool) -> Style {
        self.get(if outgoing {
            Control::BubbleOut
        } else {
            Control::BubbleIn
        })
    }

    /// These where a message is selected, which has its own colors.
    pub(super) fn of_selected(mut self) -> Self {
        for bubble in [Control::BubbleIn, Control::BubbleOut] {
            let style = &mut self.0[bubble as usize];
            *style = style.shape();
        }
        self
    }
}
