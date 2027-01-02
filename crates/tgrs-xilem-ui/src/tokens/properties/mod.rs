//! The stylesheet of Masonry's widgets: what the classes of
//! [`with_class`](crate::classes::ClassExt::with_class) look like.

use xilem::{
    Color,
    masonry::{
        core::{DefaultProperties, PropertySet, PropertyStack, Selector},
        layout::Length,
        properties::{
            Background, BorderColor, BorderWidth, CaretColor, ContentColor, CornerRadius, Padding,
            PlaceholderColor, SelectionColor, types::Gradient,
        },
        theme::default_property_set,
        widgets::{Label, Prose, TextArea, TextInput},
    },
};

use super::{
    control::{Control, Style, sides},
    palette::Palette,
    theme::Theme,
};
use crate::{
    atoms::{
        button::{CHIP, LINK_LINE, link_face},
        push_button::PushButton,
        ripple::Ripple,
        scrolled::hide_bars,
    },
    molecules::action_row::AROUND,
};

/// The look of a button.
#[derive(Debug, Clone, Copy)]
struct Look {
    /// Behind it, behind it under the pointer, and while it is pressed.
    fills: [Color; 3],
    padding: [f64; 2],
    radius: f64,
    style: Style,
    /// The wave a press makes.
    wave: Color,
}

impl Look {
    /// With `padding` and `radius`, and no background.
    const fn new(padding: [f64; 2], radius: f64) -> Self {
        Self {
            fills: [Color::TRANSPARENT; 3],
            padding,
            radius,
            style: Style {
                radius: None,
                padding: None,
                background: None,
                foreground: None,
                hover: None,
                border: None,
                border_width: None,
            },
            wave: Color::TRANSPARENT,
        }
    }

    const fn filled(self, fills: [Color; 3]) -> Self {
        Self { fills, ..self }
    }

    /// With what the theme sets instead.
    fn themed(self, style: Style) -> Self {
        let [fill, hovered, pressed] = self.fills;
        Self {
            fills: [
                style.background.unwrap_or(fill),
                style.hover.unwrap_or(hovered),
                style.hover.unwrap_or(pressed),
            ],
            padding: style.padding.unwrap_or(self.padding),
            radius: style.radius.unwrap_or(self.radius),
            style,
            ..self
        }
    }

    /// With such a wave where it is pressed.
    const fn waving(self, wave: Color) -> Self {
        Self { wave, ..self }
    }

    /// With `fill` where the pointer isn't over it.
    const fn rest(self, fill: Color) -> Self {
        let [_, hovered, pressed] = self.fills;
        self.filled([fill, hovered, pressed])
    }
}

/// The caret of a text box.
fn caret(palette: &Palette) -> CaretColor {
    let own = Some(palette.caret).filter(|own| own.components[3] > 0.0);
    CaretColor {
        color: own.unwrap_or(palette.accent_text),
    }
}

/// The looks of the buttons, by class. A class with others in it goes after them.
fn looks(theme: &Theme) -> [(&'static str, Look); 29] {
    let p = &theme.palette;
    let style = |control| theme.controls.get(control);
    let raised = [
        p.surface_elevated,
        p.surface_elevated_hover,
        p.surface_elevated_hover,
    ];
    let blue = [p.accent, p.accent_hover, p.accent_hover];
    let row = [p.surface, p.surface_hover, p.surface_elevated];
    let clear = Color::TRANSPARENT;

    let chat = Look::new([10.0, 0.0], 0.0);
    let icon = Look::new([7.0; 2], 18.0)
        .filled([clear, p.surface_elevated, p.surface_elevated_hover])
        .themed(style(Control::IconButton))
        .waving(p.ripple);
    let round = theme.spacing.radius;
    let button = Look::new([14.0, 6.0], round);
    let chip = Look::new(CHIP, theme.spacing.pill);
    let tab = Look::new([8.0, 5.0], 0.0).waving(p.ripple);
    let round_tab = theme.spacing.folder_radius;
    let folder = |rest: Color| {
        // One without a color of its own for that stays as it is
        let hovered = if p.folder_hover.components[3] > 0.0 {
            p.folder_hover
        } else {
            rest
        };
        Look::new([0.0; 2], round_tab)
            .filled([rest, hovered, hovered])
            .waving(p.folder_ripple)
    };
    let reaction = Look::new([7.0, 1.0], 10.0).filled([
        p.surface_elevated,
        p.surface_selected_hover,
        p.surface_selected_hover,
    ]);
    let reaction = reaction.themed(style(Control::Chip));
    let on_reaction = reaction.style.foreground.unwrap_or(p.text_primary);
    let reaction = reaction.waving(on_reaction.multiply_alpha(0.1));
    let strip = Look::new([0.0; 2], 10.0)
        .filled([clear, p.surface_hover, p.surface_hover])
        .waving(p.chat_ripple);
    [
        (
            "chat-row",
            chat.filled(row)
                .themed(style(Control::ChatRow))
                .waving(p.chat_ripple),
        ),
        (
            "chat-row-selected",
            chat.filled([
                p.surface_selected,
                p.surface_selected_hover,
                p.surface_selected,
            ])
            .themed(style(Control::ChatRow).shape())
            .waving(p.active_ripple),
        ),
        ("icon-btn", icon),
        ("icon-btn-active", icon.rest(p.icon_active)),
        (
            "button",
            button
                .filled(raised)
                .themed(style(Control::Button))
                .waving(p.ripple),
        ),
        (
            "button-primary",
            button
                .filled([p.button, p.button_hover, p.button_hover])
                .themed(style(Control::Button).shape())
                .waving(p.button_ripple),
        ),
        (
            "button-wide",
            Look::new([0.0; 2], round)
                .filled([p.button, p.button_hover, p.button_hover])
                .waving(p.button_ripple),
        ),
        (
            "button-quiet",
            Look::new([15.0, 0.0], round)
                .filled([clear, p.dialog_hover, p.dialog_hover])
                .waving(p.dialog_ripple),
        ),
        (
            "button-danger",
            Look::new([15.0, 0.0], round)
                .filled([clear, p.dialog_danger_hover, p.dialog_danger_hover])
                .waving(p.danger_ripple),
        ),
        ("select", Look::new([0.0; 2], 0.0)),
        (
            "country",
            Look::new([22.0, 0.0], 0.0)
                .filled([clear, p.surface_elevated, p.surface_elevated])
                .waving(p.ripple),
        ),
        (
            "chip",
            chip.filled(raised)
                .themed(style(Control::Chip))
                .waving(p.ripple),
        ),
        (
            "chip-active",
            chip.filled(blue)
                .themed(style(Control::Chip).shape())
                .waving(p.button_ripple),
        ),
        ("tab", tab.themed(style(Control::Tab))),
        ("tab-active", tab.themed(style(Control::Tab).shape())),
        (
            "action-row",
            Look::new(AROUND, round)
                .filled([clear, p.surface_hover, p.surface_hover])
                .waving(p.ripple),
        ),
        (
            "option-row",
            Look::new([0.0; 2], 0.0)
                .filled([clear, p.surface_elevated, p.surface_elevated])
                .waving(p.ripple),
        ),
        (
            "round",
            Look::new([0.0; 2], theme.spacing.pill)
                .filled([clear, p.surface_elevated, p.surface_elevated])
                .waving(p.ripple),
        ),
        (
            "cover-button",
            Look::new([0.0; 2], 8.0)
                .filled([p.profile_button, p.surface, p.surface])
                .waving(p.ripple),
        ),
        (
            "cover-corner",
            Look::new([0.0; 2], theme.spacing.pill)
                .filled([
                    clear,
                    p.surface.multiply_alpha(0.3),
                    p.surface.multiply_alpha(0.3),
                ])
                .waving(p.ripple),
        ),
        (
            "to-down",
            Look::new([0.0; 2], theme.spacing.corner_button / 2.0)
                .filled([p.to_down, p.corner_hover, p.corner_hover])
                .themed(Style {
                    border: Some(p.corner_border).filter(|line| line.components[3] > 0.0),
                    ..Style::default()
                })
                .waving(p.corner_ripple),
        ),
        (
            "pinned",
            Look::new([0.0; 2], 0.0).filled([p.pinned_bg, p.surface_hover, p.surface_hover]),
        ),
        ("folder", folder(p.bg)),
        ("folder-active", folder(p.folder_active_bg)),
        ("strip-chat", strip),
        (
            "strip-chat-active",
            strip.rest(p.surface_selected).waving(p.active_ripple),
        ),
        (
            "file",
            Look::new([8.0, 5.0], round).filled([
                p.surface_elevated,
                p.surface_hover,
                p.surface_hover,
            ]),
        ),
        ("reaction", reaction),
        ("reaction-chosen", reaction.rest(p.accent)),
    ]
}

/// A gradient from the top to the bottom.
pub(crate) fn down(stops: &[(f32, Color)]) -> Gradient {
    // Masonry says that an angle of 0 is upwards, but draws it like this
    Gradient::new_linear(0.0).with_stops(stops)
}

/// The line under a link, as what is behind it: Masonry has no border for one side.
fn underline(theme: &Theme) -> Background {
    let line = f64::from(link_face(theme).line.unwrap_or_default());
    let from = (line / (line + LINK_LINE)) as f32;
    let color = theme.palette.accent_text;
    let stops = [
        (0.0, Color::TRANSPARENT),
        (from, Color::TRANSPARENT),
        (from, color),
        (1.0, color),
    ];
    Background::Gradient(down(&stops))
}

/// What Masonry's widgets look like with `theme`. It knows by itself what is under the
/// pointer, so the views needn't be built again when that changes.
pub fn default_properties(theme: Theme) -> DefaultProperties {
    let p = theme.palette;
    let mut properties = default_property_set();

    properties.insert::<PushButton, _>(sides([12.0, 6.0]));
    properties.insert::<PushButton, _>(CornerRadius {
        radius: Length::px(theme.spacing.radius),
    });
    properties.insert::<PushButton, _>(BorderWidth {
        width: Length::ZERO,
    });
    properties.insert::<PushButton, _>(Background::Color(Color::TRANSPARENT));
    let mut buttons = PropertyStack::new();
    let hovered = |selector: Selector| selector.with_hovered(true);
    let active = |selector: Selector| selector.with_active(true);
    let fill = Background::Color;
    buttons.push_layer(hovered(Selector::new()), fill(p.surface_hover));
    buttons.push_layer(active(Selector::new()), fill(p.surface_elevated));
    for (class, look) in looks(&theme) {
        let (width, color) = look.style.line(&p);
        let [rest, under_pointer, pressed] = look.fills;
        let ripple = theme.ripple(look.wave);
        // The wave shows that it is pressed
        let pressed = if ripple == Ripple::NONE {
            pressed
        } else {
            under_pointer
        };
        let of = || Selector::classes(&[class]);
        let shape = PropertySet::one(fill(rest))
            .with(sides(look.padding))
            .with(CornerRadius {
                radius: Length::px(look.radius),
            })
            .with(BorderWidth {
                width: Length::px(width),
            })
            .with(BorderColor { color })
            .with(ripple);
        buttons.push_layer(of(), shape);
        buttons.push_layer(hovered(of()), fill(under_pointer));
        buttons.push_layer(active(of()), fill(pressed));
    }
    let bare = || Selector::classes(&["link"]);
    let around = PropertySet::one(fill(Color::TRANSPARENT))
        .with(Padding::bottom(Length::px(LINK_LINE)))
        .with(CornerRadius {
            radius: Length::ZERO,
        });
    buttons.push_layer(bare(), around);
    buttons.push_layer(hovered(bare()), underline(&theme));
    buttons.push_layer(active(bare()), underline(&theme));
    properties.insert_stack::<PushButton>(buttons);

    hide_bars(&mut properties);

    let caret = caret(&p);
    let input = theme.controls.get(Control::Input);
    let (width, color) = input.line(&p);
    properties.insert::<TextInput, _>(sides(input.padding.unwrap_or([10.0, 8.0])));
    properties.insert::<TextInput, _>(CornerRadius {
        radius: Length::px(input.radius.unwrap_or(theme.spacing.radius)),
    });
    properties.insert::<TextInput, _>(BorderWidth {
        width: Length::px(width),
    });
    properties.insert::<TextInput, _>(BorderColor { color });
    let behind = input.background.unwrap_or(p.surface_elevated);
    properties.insert::<TextInput, _>(fill(behind));
    properties.insert::<TextInput, _>(PlaceholderColor::new(p.placeholder));
    properties.insert::<TextInput, _>(caret);
    properties.insert::<TextInput, _>(SelectionColor {
        color: p.text_selection,
    });
    let mut inputs = PropertyStack::new();
    if let Some(color) = input.hover {
        inputs.push_layer(hovered(Selector::new()), fill(color));
    }
    let own = [theme.spacing.search_x, theme.spacing.search_y];
    let search = PropertySet::one(CornerRadius {
        radius: Length::px(input.radius.unwrap_or(theme.spacing.pill)),
    })
    .with(sides(input.padding.unwrap_or(own)));
    inputs.push_layer(Selector::classes(&["search"]), search);
    let composer = Selector::classes(&["composer"]);
    if input.background.is_none() && width == 0.0 {
        let own = [theme.spacing.composer_text, 6.0];
        let bare = PropertySet::one(fill(Color::TRANSPARENT));
        inputs.push_layer(composer, bare.with(sides(input.padding.unwrap_or(own))));
    } else {
        inputs.push_layer(composer, sides(input.padding.unwrap_or([10.0, 6.0])));
    }
    properties.insert_stack::<TextInput>(inputs);

    properties.insert::<Label, _>(ContentColor::new(p.text_primary));
    properties.insert::<Prose, _>(ContentColor::new(p.text_primary));
    properties.insert::<Prose, _>(caret);
    properties.insert::<Prose, _>(SelectionColor {
        color: p.text_selection,
    });
    properties.insert::<TextArea<true>, _>(ContentColor::new(p.text_primary));
    properties.insert::<TextArea<true>, _>(caret);
    properties.insert::<TextArea<true>, _>(SelectionColor {
        color: p.text_selection,
    });
    properties.insert::<TextArea<false>, _>(ContentColor::new(p.text_primary));
    properties.insert::<TextArea<false>, _>(SelectionColor {
        color: p.text_selection,
    });

    properties
}

#[cfg(test)]
mod tests;
