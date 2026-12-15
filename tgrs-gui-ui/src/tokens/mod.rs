//! Design tokens and Masonry `DefaultProperties` for `tgrs-gui`,
//! modeled on official Telegram Desktop (Night theme).

use xilem::{
    Color,
    masonry::{
        core::{DefaultProperties, PropertyStack, Selector},
        layout::Length,
        properties::{
            Background, BorderColor, BorderWidth, CaretColor, ContentColor, CornerRadius, Padding,
            PlaceholderColor, SelectionColor,
        },
        theme::default_property_set,
        widgets::{Button, Label, Prose, TextArea, TextInput},
    },
};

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

/// Builds a Masonry [`DefaultProperties`] stylesheet matching Telegram Desktop Night,
/// including native hover and active states for all widget classes without triggering
/// Xilem view rebuilds on pointer movement.
pub fn default_properties(theme: Theme) -> DefaultProperties {
    let p = theme.palette;
    let mut properties = default_property_set();

    // Button defaults: flat, borderless, Telegram Night hover/active states via classes.
    properties.insert::<Button, _>(Padding::from_vh(Length::px(6.0), Length::px(12.0)));
    properties.insert::<Button, _>(CornerRadius {
        radius: Length::px(8.0),
    });
    properties.insert::<Button, _>(BorderWidth {
        width: Length::px(0.0),
    });
    properties.insert::<Button, _>(BorderColor {
        color: Color::TRANSPARENT,
    });
    properties.insert::<Button, _>(Background::Color(Color::TRANSPARENT));

    let mut btn_stack = PropertyStack::new();
    // Base generic button hover/active fallback.
    btn_stack.push_layer(
        Selector::new().with_hovered(true),
        Background::Color(p.surface_hover),
    );
    btn_stack.push_layer(
        Selector::new().with_active(true),
        Background::Color(p.surface_elevated),
    );

    // Sidebar chat row (unselected).
    btn_stack.push_layer(
        Selector::classes(&["chat-row"]),
        Background::Color(p.surface),
    );
    btn_stack.push_layer(
        Selector::classes(&["chat-row"]).with_hovered(true),
        Background::Color(p.surface_hover),
    );
    btn_stack.push_layer(
        Selector::classes(&["chat-row"]).with_active(true),
        Background::Color(p.surface_elevated),
    );

    // Sidebar chat row (selected).
    btn_stack.push_layer(
        Selector::classes(&["chat-row-selected"]),
        Background::Color(p.surface_selected),
    );
    btn_stack.push_layer(
        Selector::classes(&["chat-row-selected"]).with_hovered(true),
        Background::Color(p.surface_selected_hover),
    );
    btn_stack.push_layer(
        Selector::classes(&["chat-row-selected"]).with_active(true),
        Background::Color(p.surface_selected),
    );

    // Flat icon button (toolbar, composer, modal close).
    btn_stack.push_layer(
        Selector::classes(&["icon-btn"]),
        Background::Color(Color::TRANSPARENT),
    );
    btn_stack.push_layer(
        Selector::classes(&["icon-btn"]).with_hovered(true),
        Background::Color(p.surface_elevated),
    );
    btn_stack.push_layer(
        Selector::classes(&["icon-btn"]).with_active(true),
        Background::Color(p.surface_elevated_hover),
    );

    // Active icon button.
    btn_stack.push_layer(
        Selector::classes(&["icon-btn-active"]),
        Background::Color(p.surface_elevated),
    );
    btn_stack.push_layer(
        Selector::classes(&["icon-btn-active"]).with_hovered(true),
        Background::Color(p.surface_elevated_hover),
    );

    // Secondary pill / chip button.
    btn_stack.push_layer(
        Selector::classes(&["chip-btn"]),
        Background::Color(p.surface_elevated),
    );
    btn_stack.push_layer(
        Selector::classes(&["chip-btn"]).with_hovered(true),
        Background::Color(p.surface_elevated_hover),
    );

    // Primary accent pill / chip button.
    btn_stack.push_layer(
        Selector::classes(&["chip-btn-primary"]),
        Background::Color(p.accent),
    );
    btn_stack.push_layer(
        Selector::classes(&["chip-btn-primary"]).with_hovered(true),
        Background::Color(p.accent_hover),
    );

    // Menu / drawer action row.
    btn_stack.push_layer(
        Selector::classes(&["action-row"]),
        Background::Color(p.surface),
    );
    btn_stack.push_layer(
        Selector::classes(&["action-row"]).with_hovered(true),
        Background::Color(p.surface_hover),
    );
    btn_stack.push_layer(
        Selector::classes(&["action-row"]).with_active(true),
        Background::Color(p.surface_elevated),
    );

    // Folder tab button.
    btn_stack.push_layer(
        Selector::classes(&["folder-tab"]),
        Background::Color(Color::TRANSPARENT),
    );
    btn_stack.push_layer(
        Selector::classes(&["folder-tab"]).with_hovered(true),
        Background::Color(p.surface_hover),
    );

    // Subtle action button inside message bubbles.
    btn_stack.push_layer(
        Selector::classes(&["bubble-action"]),
        Background::Color(Color::TRANSPARENT),
    );
    btn_stack.push_layer(
        Selector::classes(&["bubble-action"]).with_hovered(true),
        Background::Color(Color::from_rgba8(0xFF, 0xFF, 0xFF, 0x18)),
    );
    btn_stack.push_layer(
        Selector::classes(&["bubble-action"]).with_active(true),
        Background::Color(Color::from_rgba8(0xFF, 0xFF, 0xFF, 0x26)),
    );

    // Transparent hit target for right-click context menus on message bubbles.
    btn_stack.push_layer(
        Selector::classes(&["bubble-hit"]),
        Background::Color(Color::TRANSPARENT),
    );
    btn_stack.push_layer(
        Selector::classes(&["bubble-hit"]).with_hovered(true),
        Background::Color(Color::TRANSPARENT),
    );
    btn_stack.push_layer(
        Selector::classes(&["bubble-hit"]).with_active(true),
        Background::Color(Color::TRANSPARENT),
    );

    properties.insert_stack::<Button>(btn_stack);

    // TextInput defaults: borderless Telegram Night input (no harsh focus outline).
    properties.insert::<TextInput, _>(Padding::from_vh(Length::px(7.0), Length::px(12.0)));
    properties.insert::<TextInput, _>(CornerRadius {
        radius: Length::px(18.0),
    });
    properties.insert::<TextInput, _>(BorderWidth {
        width: Length::px(0.0),
    });
    properties.insert::<TextInput, _>(BorderColor {
        color: Color::TRANSPARENT,
    });
    properties.insert::<TextInput, _>(Background::Color(p.surface_elevated));
    properties.insert::<TextInput, _>(PlaceholderColor::new(p.text_secondary));
    properties.insert::<TextInput, _>(CaretColor {
        color: p.accent_text,
    });
    properties.insert::<TextInput, _>(SelectionColor { color: p.accent });
    properties.insert_stack::<TextInput>(PropertyStack::new());

    // TextArea & Prose & Label defaults.
    properties.insert::<Label, _>(ContentColor::new(p.text_primary));
    properties.insert::<Prose, _>(ContentColor::new(p.text_primary));
    properties.insert::<Prose, _>(CaretColor {
        color: p.accent_text,
    });
    properties.insert::<Prose, _>(SelectionColor { color: p.accent });
    properties.insert::<TextArea<true>, _>(ContentColor::new(p.text_primary));
    properties.insert::<TextArea<true>, _>(CaretColor {
        color: p.accent_text,
    });
    properties.insert::<TextArea<true>, _>(SelectionColor { color: p.accent });
    properties.insert::<TextArea<false>, _>(ContentColor::new(p.text_primary));
    properties.insert::<TextArea<false>, _>(SelectionColor { color: p.accent });

    properties
}

/// Spacing scale in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spacing {
    /// Extra-small gap.
    pub xs: f64,
    /// Small gap.
    pub sm: f64,
    /// Medium gap / standard padding.
    pub md: f64,
    /// Large gap / section padding.
    pub lg: f64,
    /// Corner radius for message bubbles (Telegram uses 12px).
    pub radius: f64,
    /// Corner radius for pills & search bar.
    pub pill_radius: f64,
}

impl Spacing {
    /// Standard spacing or denser compact spacing.
    pub const fn new(compact: bool) -> Self {
        if compact {
            Self {
                xs: 2.0,
                sm: 4.0,
                md: 8.0,
                lg: 12.0,
                radius: 10.0,
                pill_radius: 14.0,
            }
        } else {
            Self {
                xs: 4.0,
                sm: 8.0,
                md: 12.0,
                lg: 16.0,
                radius: 12.0,
                pill_radius: 18.0,
            }
        }
    }
}

/// Typography sizes in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Typography {
    /// Tiny metadata text (timestamps inside bubbles).
    pub micro: f32,
    /// Small metadata text (subtitles, snippets).
    pub small: f32,
    /// Body text (messages, chat titles).
    pub body: f32,
    /// Section / panel header.
    pub heading: f32,
    /// Large title (auth screen).
    pub title: f32,
}

impl Typography {
    /// Derives the type scale from the configured base font size.
    pub fn from_base(base: f32) -> Self {
        let base = base.clamp(10.0, 28.0);
        Self {
            micro: (base - 3.0).max(9.0),
            small: (base - 1.5).max(10.0),
            body: base,
            heading: base + 1.0,
            title: base + 6.0,
        }
    }
}

/// Complete visual theme passed into `tgrs-gui-ui` views.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    /// Color palette.
    pub palette: Palette,
    /// Spacing scale.
    pub spacing: Spacing,
    /// Font size scale.
    pub typography: Typography,
    /// Whether circular avatars are shown.
    pub show_avatars: bool,
    /// Maximum width for inline media previews.
    pub inline_media_max_width: f64,
}

impl Default for Theme {
    fn default() -> Self {
        Self::new(14.0, false, true, 420.0)
    }
}

impl Theme {
    /// Builds a theme from `[gui]` settings values.
    pub fn new(
        font_size: f32,
        compact_mode: bool,
        show_avatars: bool,
        inline_media_max_width: f64,
    ) -> Self {
        Self {
            palette: Palette::night(),
            spacing: Spacing::new(compact_mode),
            typography: Typography::from_base(font_size),
            show_avatars,
            inline_media_max_width,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_spacing_is_tighter_than_normal() {
        let normal = Spacing::new(false);
        let compact = Spacing::new(true);
        assert!(compact.md < normal.md);
        assert!(compact.sm < normal.sm);
    }

    #[test]
    fn typography_scales_from_base() {
        let t = Typography::from_base(16.0);
        assert!(t.micro < t.small);
        assert!(t.small < t.body);
        assert!(t.body < t.heading);
        assert!(t.heading < t.title);
    }
}
