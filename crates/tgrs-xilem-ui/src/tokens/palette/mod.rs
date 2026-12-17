//! Telegram Desktop Night color palette.

use xilem::Color;

/// Color palette matching Telegram Desktop's official Night theme.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    /// Chat canvas background (`#0E1621`).
    pub bg: Color,
    /// Sidebar, header, and composer surface (`#17212B`).
    pub surface: Color,
    /// Sidebar row hover surface (`#202B36`).
    pub surface_hover: Color,
    /// Search input, modals, and icon button hover surfaces (`#242F3D`).
    pub surface_elevated: Color,
    /// Elevated button hover (`#2D3B4D`).
    pub surface_elevated_hover: Color,
    /// Active/selected chat row (`#2B5278`).
    pub surface_selected: Color,
    /// Active/selected chat row hover (`#2E5A85`).
    pub surface_selected_hover: Color,
    /// Hairline divider between panes (`#0E1621` / `#101921`).
    pub border: Color,
    /// Primary text (`#F5F5F5`).
    pub text_primary: Color,
    /// Secondary/metadata text (`#7F91A4`).
    pub text_secondary: Color,
    /// Muted timestamp on incoming bubbles (`#6C7883`).
    pub meta_in: Color,
    /// Muted timestamp/checks on outgoing bubbles (`#82B1D9`).
    pub meta_out: Color,
    /// Primary Telegram blue accent (`#5288C1`).
    pub accent: Color,
    /// Primary Telegram blue hover (`#5E94CE`).
    pub accent_hover: Color,
    /// Bright accent text for links & active tabs (`#6AB2F2`).
    pub accent_text: Color,
    /// Text on accent background (`#FFFFFF`).
    pub accent_fg: Color,
    /// Incoming message bubble (`#182533`).
    pub bubble_in: Color,
    /// Outgoing message bubble (`#2B5278`).
    pub bubble_out: Color,
    /// Selected message bubble highlight (`#24425E`).
    pub bubble_selected: Color,
    /// Unread counter badge (unmuted, `#5288C1`).
    pub badge_unread: Color,
    /// Unread counter badge (muted, `#3E546A`).
    pub badge_muted: Color,
    /// Date divider pill (`#1D2A39`).
    pub date_pill: Color,
    /// Error / destructive action (`#E05D5D`).
    pub danger: Color,
    /// Warning (`#E5B567`).
    pub warning: Color,
    /// Success / online (`#5DC178`).
    pub success: Color,
}

impl Default for Palette {
    fn default() -> Self {
        Self::night()
    }
}

impl Palette {
    /// Official Telegram Desktop Night theme palette.
    pub const fn night() -> Self {
        Self {
            bg: Color::from_rgb8(0x0E, 0x16, 0x21),
            surface: Color::from_rgb8(0x17, 0x21, 0x2B),
            surface_hover: Color::from_rgb8(0x20, 0x2B, 0x36),
            surface_elevated: Color::from_rgb8(0x24, 0x2F, 0x3D),
            surface_elevated_hover: Color::from_rgb8(0x2D, 0x3B, 0x4D),
            surface_selected: Color::from_rgb8(0x2B, 0x52, 0x78),
            surface_selected_hover: Color::from_rgb8(0x2E, 0x5A, 0x85),
            border: Color::from_rgb8(0x10, 0x19, 0x21),
            text_primary: Color::from_rgb8(0xF5, 0xF5, 0xF5),
            text_secondary: Color::from_rgb8(0x7F, 0x91, 0xA4),
            meta_in: Color::from_rgb8(0x6C, 0x78, 0x83),
            meta_out: Color::from_rgb8(0x82, 0xB1, 0xD9),
            accent: Color::from_rgb8(0x52, 0x88, 0xC1),
            accent_hover: Color::from_rgb8(0x5E, 0x94, 0xCE),
            accent_text: Color::from_rgb8(0x6A, 0xB2, 0xF2),
            accent_fg: Color::from_rgb8(0xFF, 0xFF, 0xFF),
            bubble_in: Color::from_rgb8(0x18, 0x25, 0x33),
            bubble_out: Color::from_rgb8(0x2B, 0x52, 0x78),
            bubble_selected: Color::from_rgb8(0x24, 0x42, 0x5E),
            badge_unread: Color::from_rgb8(0x52, 0x88, 0xC1),
            badge_muted: Color::from_rgb8(0x3E, 0x54, 0x6A),
            date_pill: Color::from_rgb8(0x1D, 0x2A, 0x39),
            danger: Color::from_rgb8(0xE0, 0x5D, 0x5D),
            warning: Color::from_rgb8(0xE5, 0xB5, 0x67),
            success: Color::from_rgb8(0x5D, 0xC1, 0x78),
        }
    }
}
