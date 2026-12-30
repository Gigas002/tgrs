//! Combined GUI theme token bundle.

use super::{
    control::Controls,
    palette::Palette,
    spacing::Spacing,
    typeface::{Face, Faces},
    typography::Typography,
};
use crate::icons::Icons;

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
    /// Whether circular avatars are shown.
    pub show_avatars: bool,
}

impl Theme {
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
