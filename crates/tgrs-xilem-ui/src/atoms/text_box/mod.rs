//! Text boxes.

use xilem::{
    AnyWidgetView, Color, TextAlign, WidgetView,
    masonry::{
        core::ArcStr,
        layout::{Dim, Length, UnitPoint},
        parley::LineHeight,
        properties::{LineBreaking, Padding, types::CrossAxisAlignment},
    },
    style::Style,
    view::{FlexExt, TextInput, ZStackExt, flex_row, sized_box, text_input, zstack},
};

use super::label::lettered;
use crate::{
    atoms::push_button::button,
    classes::ClassExt,
    focus::focus_on,
    icons::svg_icon,
    tokens::{Control, Face, Theme, font::dots, sides},
};

#[cfg(test)]
mod tests;

/// Around the text of an underlined field: at its sides, over and under it.
const FIELD_PADDING: [f64; 3] = [3.0, 27.0, 6.0];

/// What a [`field`] is there for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// A field of a form.
    Field,
    /// A field of a form that shows an example of what to type, not what it is for.
    Example,
    /// A narrow field of a form with its text in the middle, before the one it belongs to.
    Short,
    /// The field after a [`Self::Short`] one. With a line under it, neither shows what it is
    /// for.
    AfterShort,
    /// A field to search with, which never has a line under it.
    Search,
    /// Only the text, on what the caller draws.
    Bare,
    /// A field for a secret.
    Secret {
        /// What is typed can be read.
        shown: bool,
    },
}

/// A text box of a form.
#[derive(Debug, Clone)]
pub struct Field {
    /// What is in it.
    pub text: String,
    /// What it is for, or what to type.
    pub purpose: ArcStr,
    /// How it looks.
    pub look: Look,
    /// It gets the focus when this changes to another number than 0.
    pub focus: u64,
    /// It has the focus.
    pub active: bool,
    /// Where the caret goes when `text` isn't what was typed.
    pub caret: Option<usize>,
}

/// A text box with `value` in it, or the faint `placeholder`; `on_change` gets what it holds
/// after a change.
pub fn text_box<State: 'static, F: Fn(&mut State, String) + Send + Sync + 'static>(
    value: String,
    placeholder: impl Into<ArcStr>,
    theme: Theme,
    on_change: F,
) -> TextInput<State, ()> {
    let face = theme.faces.input;
    let own = theme.controls.get(Control::Input).foreground;
    text_input(value, on_change)
        .text_color(own.unwrap_or(theme.palette.text_primary))
        .placeholder(placeholder)
        .font(face.family())
        .text_size(face.size)
        .weight(face.weight)
}

/// The font of a field of a form.
fn form_face(theme: &Theme) -> Face {
    let face = theme.faces.input;
    face.sized(theme.form.text_size.unwrap_or(face.size))
}

/// A text box of a form: `on_change` gets what it holds after a change, `on_enter` is what the
/// key does, and `moved` gets whether it has the focus when that changes.
pub fn field<State: 'static>(
    field: Field,
    theme: Theme,
    on_change: impl Fn(&mut State, String) + Send + Sync + 'static,
    on_enter: impl Fn(&mut State) + Send + Sync + 'static,
    moved: impl Fn(&mut State, bool) + Send + Sync + 'static,
) -> Box<AnyWidgetView<State>> {
    let face = form_face(&theme);
    let framed = matches!(field.look, Look::Search | Look::Bare);
    let underlined = theme.form.underlined && !framed;
    let empty = field.text.is_empty();
    let placeholder = if underlined {
        ArcStr::default()
    } else {
        field.purpose.clone()
    };
    let input = text_box(field.text, placeholder, theme, on_change)
        .text_size(face.size)
        .on_enter(move |state, _| on_enter(state));
    let input = match field.look {
        Look::Secret { shown: false } => input.font(dots()),
        Look::Short => input.text_alignment(TextAlign::Center),
        _ => input,
    };
    if field.look == Look::Bare {
        let input = input
            .text_size(theme.faces.input.size)
            .text_color(theme.palette.text_primary)
            .padding(Padding::ZERO)
            .background_color(Color::TRANSPARENT)
            .border(Color::TRANSPARENT, Length::ZERO)
            .dims((Dim::Stretch, Dim::MaxContent));
        return focus_on(field.focus, input, moved)
            .hint(theme.faces.input)
            .caret(field.caret)
            .boxed();
    }
    if !underlined {
        return focus_on(field.focus, input, moved)
            .tight()
            .hint(face)
            .caret(field.caret)
            .boxed();
    }
    let purpose = purpose_at(field.look, empty && !field.active).map(|(y, scale)| {
        let purpose = lettered(field.purpose, face.sized(face.size * scale))
            .line_height(LineHeight::FontSizeRelative(1.25))
            .color(theme.palette.placeholder);
        sized_box(purpose).padding(Padding {
            left: Length::px(FIELD_PADDING[0]),
            top: Length::px(y),
            ..Padding::ZERO
        })
    });
    let [side, top, _] = FIELD_PADDING;
    let (height, line) = (field_height(face), f64::from(face.size) * 1.25);
    let left = if field.look == Look::AfterShort {
        side + 9.0
    } else {
        side
    };
    let input = input
        .text_color(theme.palette.text_primary)
        .padding(Padding {
            left: Length::px(left),
            right: Length::px(side),
            top: Length::px(top),
            bottom: Length::px(height - top - line),
        })
        .background_color(Color::TRANSPARENT)
        .border(Color::TRANSPARENT, Length::ZERO)
        .corner_radius(Length::ZERO)
        .dims((Dim::Stretch, Length::px(height)));
    let input = focus_on(field.focus, input, moved)
        .tight()
        .caret(field.caret);
    zstack((line_under(field.active, height, theme), purpose, input))
        .alignment(UnitPoint::TOP_LEFT)
        .dims((Dim::Stretch, Length::px(height)))
        .boxed()
}

/// A field of a form that isn't typed in: a press opens something to choose from, and it shows
/// what was `chosen`. The SVG `arrow` tells it from the others.
pub fn select<State: 'static>(
    chosen: String,
    arrow: &'static str,
    theme: Theme,
    on_click: impl Fn(&mut State) + Send + Sync + 'static,
) -> Box<AnyWidgetView<State>> {
    /// Width of the arrow's picture, over a line and in a box.
    const ARROW: [f64; 2] = [22.0, 16.0];

    let face = form_face(&theme);
    let arrow = |size| svg_icon(arrow, theme.palette.text_secondary, size);
    if !theme.form.underlined {
        let style = theme.controls.get(Control::Input);
        let chosen = lettered(chosen, face).color(theme.palette.text_primary);
        let line = flex_row((chosen.flex(1.0), arrow(ARROW[1])))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(Length::px(theme.spacing.sm))
            .width(Dim::Stretch);
        let fill = style.background.unwrap_or(theme.palette.surface_elevated);
        let radius = style.radius.unwrap_or(theme.spacing.radius);
        let (width, color) = style.line(&theme.palette);
        return button(line, on_click)
            .with_class("select")
            .padding(sides(style.padding.unwrap_or([12.0, 7.0])))
            .background_color(fill)
            .border(color, Length::px(width))
            .corner_radius(Length::px(radius))
            .boxed();
    }
    let [side, top, _] = FIELD_PADDING;
    let height = field_height(face);
    let at = |left: f64, right: f64, top: f64| Padding {
        left: Length::px(left),
        right: Length::px(right),
        top: Length::px(top),
        bottom: Length::ZERO,
    };
    let chosen = lettered(chosen, face.in_lines(face.size * 1.25))
        .color(theme.palette.text_primary)
        .line_break_mode(LineBreaking::Clip);
    let chosen = sized_box(chosen)
        .padding(at(side, side + ARROW[0], top))
        .width(Dim::Stretch);
    let arrow = sized_box(arrow(ARROW[0])).padding(at(0.0, side, 30.0));
    let field = zstack((
        line_under(false, height, theme),
        chosen.alignment(UnitPoint::TOP_LEFT),
        arrow.alignment(UnitPoint::TOP_RIGHT),
    ))
    .alignment(UnitPoint::TOP_LEFT)
    .dims((Dim::Stretch, Length::px(height)));
    button(field, on_click)
        .with_class("select")
        .dims((Dim::Stretch, Length::px(height)))
        .boxed()
}

/// Where a field over a line says what it is for, if it does: how far under its top, and how
/// large that is compared to what is typed. It is where the text comes while the field `waits`
/// for it, and over it otherwise; an example is gone then.
fn purpose_at(look: Look, waits: bool) -> Option<(f64, f32)> {
    match look {
        Look::Short | Look::AfterShort => None,
        _ if waits => Some((FIELD_PADDING[1], 1.0)),
        Look::Example | Look::Search | Look::Bare => None,
        Look::Field | Look::Secret { .. } => Some((6.0, 0.8)),
    }
}

/// The height of a field over its line, the same in every font of a size.
fn field_height(face: Face) -> f64 {
    let [_, top, bottom] = FIELD_PADDING;
    top + f64::from(face.size) * 1.75 + bottom
}

/// The line under a field `height` high, thicker when it is `active`: typed in.
fn line_under<State: 'static>(
    active: bool,
    height: f64,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    let (line, color) = if active {
        (2.0, theme.palette.field_line_active)
    } else {
        (1.0, theme.palette.field_line)
    };
    let line = sized_box(super::label::label(""))
        .dims((Dim::Stretch, Length::px(line)))
        .background_color(color);
    zstack((line,))
        .alignment(UnitPoint::BOTTOM)
        .dims((Dim::Stretch, Length::px(height)))
}
