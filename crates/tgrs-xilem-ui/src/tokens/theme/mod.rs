//! Combined GUI theme token bundle.

use xilem::Color;

use super::{
    control::Controls,
    motion::Motion,
    palette::Palette,
    spacing::Spacing,
    typeface::{Face, Faces},
    typography::Typography,
};
use crate::{atoms::ripple::Ripple, icons::Icons};

/// How the text boxes of forms look.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Form {
    /// They have a line under them, and no box.
    pub underlined: bool,
    /// The size of what is typed, if it isn't that of other text boxes.
    pub text_size: Option<f32>,
}

/// Complete visual theme passed into `tgrs-xilem-ui` views.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    /// Color palette.
    pub palette: Palette,
    /// Spacing scale.
    pub spacing: Spacing,
    /// Font size scale.
    pub typography: Typography,
    /// The font of each element.
    pub faces: Faces,
    /// What the theme sets for each kind of control.
    pub controls: Controls,
    /// The text boxes of forms.
    pub form: Form,
    /// The icons the design system draws by itself.
    pub icons: Icons,
    /// What moves, and how.
    pub motion: Motion,
    /// Whether circular avatars are shown.
    pub show_avatars: bool,
    /// What is drawn with it is in a selected message.
    pub in_selected: bool,
}

impl Theme {
    /// This for what is in a message: with other colors if that `is_selected`.
    #[must_use]
    pub fn in_message(self, is_selected: bool) -> Self {
        if !is_selected {
            return self;
        }
        Self {
            palette: self.palette.of_selected(),
            controls: self.controls.of_selected(),
            in_selected: true,
            ..self
        }
    }

    /// What is over the pictures in it: something in a selected message only.
    pub fn over_pictures(&self) -> Color {
        if self.in_selected {
            self.palette.selected_picture
        } else {
            Color::TRANSPARENT
        }
    }

    /// The same over the stickers and the large emoji without a bubble, where these are.
    pub fn over_stickers(&self) -> Color {
        if self.in_selected {
            self.palette.selected_sticker
        } else {
            Color::TRANSPARENT
        }
    }

    /// The wave of this `color` a press makes, if the theme wants that.
    pub fn ripple(&self, color: Color) -> Ripple {
        if !self.motion.rippling {
            return Ripple::NONE;
        }
        Ripple {
            color,
            still: self.motion.still,
            ..Ripple::NONE
        }
    }

    /// Text of the theme that is `size` high, in lines as high as those of the other GUIs.
    pub fn text(&self, size: f32) -> Face {
        Face::new(None, size, false).in_lines(size * 1.25)
    }

    /// Text that is `size` high in Telegram Desktop, in lines `line` high: as much larger or
    /// smaller than normal text here as there.
    pub fn scaled(&self, size: f32, line: f32) -> Face {
        /// The size of normal text there.
        const THEIR_BODY: f32 = 13.0;

        let scale = self.typography.body / THEIR_BODY;
        Face::new(None, scale * size, false).in_lines(scale * line)
    }
}
