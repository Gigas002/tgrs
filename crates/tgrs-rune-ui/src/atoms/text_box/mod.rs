//! Text boxes over an editor of the caller, who binds it with `on_edit`.

use rune::{El, TextEdit, el, text_input, tok::TextStyle};

use super::label::text;
use crate::tokens::{Control, Form, NightPalette as P, Size, Style, Typeface};

/// Rows the composer grows to before it scrolls.
const COMPOSER_ROWS: f32 = 8.0;

/// Around the text of an [`underlined`] field: at its sides, over and under it.
const FIELD_PADDING: [f32; 3] = [3.0, 27.0, 6.0];

/// How a [`text_box`] looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// A field of a form.
    Field,
    /// A field of a form that shows an example of what to type, not what it is for.
    Example,
    /// The round search box.
    Search,
    /// A field for a secret, which can't be copied from it.
    Secret {
        /// What is typed can be read.
        shown: bool,
    },
}

impl Look {
    /// It has a line under it, which [`underlined`] draws.
    pub fn is_underlined(self) -> bool {
        self != Self::Search && Form::get().underlined
    }
}

/// One line of text, as wide as there is space.
pub fn text_box(edit: &TextEdit, placeholder: &str, look: Look) -> El {
    let input = match look {
        Look::Search => boxed(field(edit, placeholder), Size::pill(), [14.0, 7.0]),
        _ if look.is_underlined() => field(edit, "")
            .label(placeholder)
            .font(form_font())
            .single_line()
            .w_full()
            .shrink()
            .no_focus_ring(),
        _ => boxed(
            field(edit, placeholder).font(form_font()),
            Size::radius(),
            [10.0, 8.0],
        ),
    };
    match look {
        Look::Secret { shown } => input.secure().revealed(shown),
        Look::Field | Look::Example | Look::Search => input,
    }
}

fn boxed(input: El, radius: f32, [px, py]: [f32; 2]) -> El {
    let input = input
        .single_line()
        .w_full()
        .shrink()
        .px(px)
        .py(py)
        .radius(radius)
        .fill(P::surface_elevated());
    Control::Input
        .style()
        .on(input)
        .focus_ring(1.0, 0.0, P::accent())
}

/// The font of a field of a form.
fn form_font() -> TextStyle {
    let font = Typeface::input();
    TextStyle {
        size: Form::get().text_size.unwrap_or(font.size),
        ..font
    }
}

/// `field` of a form over its line, which is thicker when it is `active`: typed in. What it
/// is for is where the text comes while it is `empty`, and over it otherwise; an example
/// is gone then.
pub fn underlined(field: El, placeholder: &str, look: Look, empty: bool, active: bool) -> El {
    let [side, top, bottom] = FIELD_PADDING;
    let form = form_font();
    // As high in every font size as in the usual one
    let row = form.size * 1.4;
    let waits = empty && !active;
    let (font, y) = if waits {
        (form, top)
    } else {
        let size = form.size * 0.8;
        (TextStyle { size, ..form }, 6.0)
    };
    let purpose = text(placeholder, font, P::placeholder())
        .pin(Some(side), Some(y), None, None)
        .a11y_hidden()
        .inert();
    let (height, color) = if active {
        (2.0, P::field_line_active())
    } else {
        (1.0, P::field_line())
    };
    let line = el().h(height).fill(color);
    el().w_full()
        .shrink()
        .px(side)
        .pt(top)
        .pb(bottom)
        .h(top + row + bottom)
        .child(field)
        .children((waits || look != Look::Example).then_some(purpose))
        .child(line.pin(Some(0.0), None, Some(0.0), Some(0.0)).inert())
}

/// Where a message is written: grows with its text; `Shift+Enter` starts a new line.
pub fn composer(edit: &TextEdit, placeholder: &str) -> El {
    let row = Typeface::input().size * 1.43;
    let style = Control::Input.style();
    // On the composer's panel, unless the theme says more
    let [x, y] = style
        .padding
        .unwrap_or(match (style.background, style.line()) {
            (None, None) => [4.0, 6.0],
            _ => [10.0, 6.0],
        });
    let field = field(edit, placeholder)
        .px(x)
        .py(y)
        .radius(Size::radius())
        .max_h(row * COMPOSER_ROWS + y * 2.0);
    let padding = None;
    Style { padding, ..style }.on(field)
}

fn field(edit: &TextEdit, placeholder: &str) -> El {
    let typed = Control::Input.style().foreground;
    text_input(edit, Typeface::input())
        .label(placeholder)
        .placeholder(placeholder, P::placeholder())
        .color(typed.unwrap_or_else(P::text_primary))
        .selection_color(P::text_selection())
}
