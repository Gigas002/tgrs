//! Masonry `DefaultProperties` stylesheet for Telegram Desktop Night.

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

use super::theme::Theme;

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
