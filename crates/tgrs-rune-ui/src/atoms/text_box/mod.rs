//! Text boxes over an editor of the caller, who binds it with `on_edit`.

use rune::{El, TextEdit, text_input};

use super::label::font;
use crate::tokens::{NightPalette as P, Size};

/// Rows the composer grows to before it scrolls.
const COMPOSER_ROWS: f32 = 8.0;

/// How a [`text_box`] looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// A field of a form.
    Field,
    /// The round search box.
    Search,
    /// A field for a secret, which can't be copied from it.
    Secret {
        /// What is typed can be read.
        shown: bool,
    },
}

/// One line of text, as wide as there is space.
pub fn text_box(edit: &TextEdit, placeholder: &str, look: Look) -> El {
    let (radius, px, py) = match look {
        Look::Search => (18.0, 14.0, 7.0),
        Look::Field | Look::Secret { .. } => (8.0, 10.0, 8.0),
    };
    let input = field(edit, placeholder)
        .single_line()
        .w_full()
        .shrink()
        .px(px)
        .py(py)
        .radius(radius)
        .fill(P::surface_elevated())
        .focus_ring(1.0, 0.0, P::accent());
    match look {
        Look::Secret { shown } => input.secure().revealed(shown),
        Look::Field | Look::Search => input,
    }
}

/// Where a message is written: grows with its text; `Shift+Enter` starts a new line.
pub fn composer(edit: &TextEdit, placeholder: &str) -> El {
    let row = Size::body() * 1.43;
    field(edit, placeholder)
        .px(4.0)
        .py(6.0)
        .max_h(row * COMPOSER_ROWS + 12.0)
}

fn field(edit: &TextEdit, placeholder: &str) -> El {
    text_input(edit, font(Size::body()))
        .label(placeholder)
        .placeholder(placeholder, P::text_secondary())
        .color(P::text_primary())
        .selection_color(P::text_selection())
}
