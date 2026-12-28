//! Combined GUI theme token bundle.

use super::{
    control::Controls, palette::Palette, spacing::Spacing, typeface::Faces, typography::Typography,
};
use crate::icons::Icons;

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
    /// The icons the design system draws by itself.
    pub icons: Icons,
    /// Whether circular avatars are shown.
    pub show_avatars: bool,
    /// Whether message bubbles draw directional corner tails.
    pub bubble_tails: bool,
}
