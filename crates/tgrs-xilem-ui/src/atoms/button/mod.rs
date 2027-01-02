//! Buttons, which look as [`default_properties`](crate::tokens::default_properties) says.

use crate::atoms::{label::lettered, pointed::pointed, push_button::button, ripple::Over};
use xilem::{
    AnyWidgetView, Color, WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::{Dimensions, types::CrossAxisAlignment},
    },
    style::Style,
    view::{flex_row, sized_box},
};

use crate::{
    classes::ClassExt,
    icons::svg_icon,
    tokens::{Control, Face, Theme, sides},
};

/// A button of a panel, with an icon, a text or both.
#[derive(Debug, Clone, Default)]
pub struct PanelButton {
    /// Its SVG.
    pub icon: Option<&'static str>,
    /// Its text.
    pub text: Option<String>,
    /// What it opens is open, or what it turns on is on.
    pub active: bool,
    /// It is the main thing to do.
    pub main: bool,
    /// Its color, if it isn't that of the others.
    pub color: Option<Color>,
}

/// How large the buttons of a panel are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanelLook {
    /// Their icons.
    pub icon: f64,
    /// Around those: at their sides, and over and under them.
    pub padding: [f64; 2],
}

impl Default for PanelLook {
    fn default() -> Self {
        Self {
            icon: 20.0,
            padding: [7.0; 2],
        }
    }
}

/// `look` for a panel whose buttons have the look `panel`, filled only under the pointer or
/// while it is active.
pub fn panel_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    look: PanelButton,
    panel: PanelLook,
    theme: Theme,
    on_click: F,
) -> Box<AnyWidgetView<State>> {
    let (palette, style) = (theme.palette, theme.controls.get(Control::IconButton));
    let usual = look.color.or(style.foreground);
    let color = if look.main {
        palette.send
    } else if look.active {
        palette.accent_text
    } else {
        usual.unwrap_or(palette.text_secondary)
    };
    let class = if look.active {
        "icon-btn-active"
    } else {
        "icon-btn"
    };
    let inside = |color: Color| {
        let icon = look.icon.map(|icon| svg_icon(icon, color, panel.icon));
        let text = look.text.clone();
        flex_row((
            icon,
            text.map(|text| lettered(text, theme.faces.button).color(color)),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(6.0))
        // Else it takes all of a panel's width
        .dims(Dimensions::new(
            Dim::MaxContent,
            Length::px(panel.icon).into(),
        ))
    };
    let circle = theme.spacing.icon_ripple;
    let over = if look.text.is_none() && circle > 0.0 {
        Over::Middle(circle)
    } else {
        Over::All
    };
    let of = |inside: Box<AnyWidgetView<State>>| {
        button(inside, on_click)
            .with_class(class)
            .prop(theme.ripple(palette.ripple).over(over))
            .padding(sides(style.padding.unwrap_or(panel.padding)))
            .corner_radius(Length::px(style.radius.unwrap_or(panel.icon)))
    };
    let hovered = palette.icon_hover;
    if look.active || look.main || hovered.components[3] == 0.0 {
        return of(inside(color).boxed()).boxed();
    }
    // The button is as large as with what is over it
    let room = of(inside(Color::TRANSPARENT).boxed());
    pointed(room, [inside(color), inside(hovered)]).boxed()
}

/// A round button with the SVG `icon`; `active` while what it opens is open.
pub fn svg_icon_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    icon: &'static str,
    active: bool,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let look = PanelButton {
        icon: Some(icon),
        active,
        ..PanelButton::default()
    };
    panel_button(look, PanelLook::default(), theme, on_click)
}

fn lettered_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    text: String,
    face: Face,
    (class, fg): (&'static str, Color),
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    button(lettered(text, face).color(fg), on_click).with_class(class)
}

/// A button saying `text`; `main` for the main thing to do.
pub fn text_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    text: String,
    main: bool,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let look = if main {
        ("button-primary", theme.palette.accent_fg)
    } else {
        let own = theme.controls.get(Control::Button).foreground;
        ("button", own.unwrap_or(theme.palette.text_primary))
    };
    lettered_button(text, theme.faces.button, look, on_click)
}

/// The main thing to do on a page, as wide as there is space.
pub fn wide_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    text: &str,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let text = lettered(text, theme.scaled(14.0, 20.0).bold()).color(theme.palette.accent_fg);
    button(text, on_click)
        .with_class("button-wide")
        .dims((Dim::Stretch, Length::px(42.0)))
}

/// A button with nothing around its `text` until the pointer is over it: one of a box, and of
/// a page where Telegram Desktop has the same one.
pub fn dialog_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    text: &str,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let look = ("button-quiet", theme.palette.accent_text);
    sized_button(text, look, theme, on_click)
}

/// One of a box that destroys something.
pub fn danger_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    text: &str,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let look = ("button-danger", theme.palette.danger);
    sized_button(text, look, theme, on_click)
}

/// A button of a box, of this class and with its text in this color.
fn sized_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    text: &str,
    (class, color): (&'static str, Color),
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let text = lettered(text, theme.scaled(14.0, 20.0).bold()).color(color);
    button(text, on_click)
        .with_class(class)
        .height(Length::px(34.0))
}

/// Another thing to do, as a line of text with a line under it while the mouse is over it.
pub fn link<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    text: &str,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let text = lettered(text, link_face(&theme)).color(theme.palette.accent_text);
    let height = f64::from(link_face(&theme).line.unwrap_or_default()) + LINK_LINE;
    button(text, on_click)
        .with_class("link")
        .dims((Dim::MaxContent, Length::px(height)))
}

/// The height of the line under a [`link`].
pub(crate) const LINK_LINE: f64 = 1.0;

/// The font of a [`link`].
pub(crate) fn link_face(theme: &Theme) -> Face {
    theme.scaled(13.0, 18.0)
}

/// Width of the button for a QR code.
pub const QR: f64 = 34.0;

/// The button for a QR code, with the SVG at `path`.
pub fn qr_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    path: &'static str,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    button(svg_icon(path, theme.palette.option_value, 24.0), on_click)
        .with_class("round")
        .dims((Length::px(QR), Length::px(QR)))
}

/// At the sides of the text of a [`chip`], and over and under it.
pub(crate) const CHIP: [f64; 2] = [12.0, 4.0];

/// A small rounded button of a group, such as a filter.
pub fn chip<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    text: String,
    active: bool,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let style = theme.controls.get(Control::Chip);
    let look = if active {
        ("chip-active", theme.palette.accent_fg)
    } else {
        let own = style.foreground;
        ("chip", own.unwrap_or(theme.palette.text_primary))
    };
    let face = theme.text(theme.typography.small);
    let [_, around] = style.padding.unwrap_or(CHIP);
    let line = style.line(&theme.palette).0;
    // Masonry's buttons are higher than this if they may
    let height = f64::from(face.line.unwrap_or_default()) + 2.0 * (around + line);
    sized_box(lettered_button(text, face, look, on_click)).height(Length::px(height))
}
