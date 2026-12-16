//! Official Telegram Desktop Night theme palette and visual helpers for `tgrs-gpui`.

use gpui::{Hsla, Rgba, rgb, rgba};

/// Official Telegram Desktop Night theme colors.
pub struct NightPalette;

impl NightPalette {
    /// Chat canvas background (`#0E1621`).
    pub fn bg() -> Rgba {
        rgb(0x0E1621)
    }
    /// Sidebar, header, and composer surface (`#17212B`).
    pub fn surface() -> Rgba {
        rgb(0x17212B)
    }
    /// Sidebar row / menu item hover (`#202B36`).
    pub fn surface_hover() -> Rgba {
        rgb(0x202B36)
    }
    /// Search input, modals, and icon button hover (`#242F3D`).
    pub fn surface_elevated() -> Rgba {
        rgb(0x242F3D)
    }
    /// Active/selected chat row (`#2B5278`).
    pub fn surface_selected() -> Rgba {
        rgb(0x2B5278)
    }
    /// Active/selected chat row hover (`#2E5A85`).
    pub fn surface_selected_hover() -> Rgba {
        rgb(0x2E5A85)
    }
    /// Hairline pane divider (`#101921`).
    pub fn border() -> Rgba {
        rgb(0x101921)
    }
    /// Popover / context menu subtle border (`#2B3948`).
    pub fn popover_border() -> Rgba {
        rgb(0x2B3948)
    }
    /// Primary text (`#F5F5F5`).
    pub fn text_primary() -> Rgba {
        rgb(0xF5F5F5)
    }
    /// Secondary / muted text & icons (`#7F91A4`).
    pub fn text_secondary() -> Rgba {
        rgb(0x7F91A4)
    }
    /// Incoming bubble timestamp (`#6C7883`).
    pub fn meta_in() -> Rgba {
        rgb(0x6C7883)
    }
    /// Outgoing bubble timestamp & checkmarks (`#82B1D9`).
    pub fn meta_out() -> Rgba {
        rgb(0x82B1D9)
    }
    /// Telegram primary blue accent (`#5288C1`).
    pub fn accent() -> Rgba {
        rgb(0x5288C1)
    }
    /// Bright accent text for links, active tabs, and send plane (`#6AB2F2`).
    pub fn accent_text() -> Rgba {
        rgb(0x6AB2F2)
    }
    /// Incoming message bubble (`#182533`).
    pub fn bubble_in() -> Rgba {
        rgb(0x182533)
    }
    /// Outgoing message bubble (`#2B5278`).
    pub fn bubble_out() -> Rgba {
        rgb(0x2B5278)
    }
    /// Selected message row highlight overlay (`rgba(82, 136, 193, 0.22)`).
    pub fn selection_overlay() -> Rgba {
        rgba(0x5288C138)
    }
    /// Unread badge (unmuted, `#5288C1`).
    pub fn badge_unread() -> Rgba {
        rgb(0x5288C1)
    }
    /// Unread badge (muted, `#3E546A`).
    pub fn badge_muted() -> Rgba {
        rgb(0x3E546A)
    }
    /// Date divider pill (`#1D2A39`).
    pub fn date_pill() -> Rgba {
        rgb(0x1D2A39)
    }
    /// Reply bar translucent backdrop inside bubbles.
    pub fn reply_bg() -> Rgba {
        rgba(0x0E162160)
    }
    /// Destructive / error (`#E05D5D`).
    pub fn danger() -> Rgba {
        rgb(0xE05D5D)
    }
    /// Text selection highlight in inputs (`rgba(82, 136, 193, 0.45)`).
    pub fn text_selection() -> Hsla {
        rgba(0x5288C170).into()
    }
}

/// Computes up to two uppercase initials from a display name.
pub fn initials_of(name: &str) -> String {
    let out: String = name
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .flat_map(char::to_uppercase)
        .collect();
    if out.is_empty() { "?".to_owned() } else { out }
}

/// Deterministic Telegram-style avatar & sender-name color from a numeric id.
pub fn avatar_color(id: i64) -> Rgba {
    const COLORS: [u32; 6] = [0xE17076, 0xEDA86C, 0xA695E7, 0x7BC862, 0x65AADD, 0xEE7AAE];
    let idx = (id.unsigned_abs() as usize) % COLORS.len();
    rgb(COLORS[idx])
}
