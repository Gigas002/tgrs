//! Text boxes.

use xilem::{
    masonry::core::ArcStr,
    view::{TextInput, text_input},
};

use crate::tokens::{Control, Theme};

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
