//! Text boxes over an editor of the caller, who binds it with `on_edit`.

use rune::{El, TextEdit, text_input};

use crate::tokens::{Control, NightPalette as P, Size, Style, Typeface};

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
        Look::Search => (Size::pill(), 14.0, 7.0),
        Look::Field | Look::Secret { .. } => (Size::radius(), 10.0, 8.0),
    };
    let input = field(edit, placeholder)
        .single_line()
        .w_full()
        .shrink()
        .px(px)
        .py(py)
        .radius(radius)
        .fill(P::surface_elevated());
    let input = Control::Input
        .style()
        .on(input)
        .focus_ring(1.0, 0.0, P::accent());
    match look {
        Look::Secret { shown } => input.secure().revealed(shown),
        Look::Field | Look::Search => input,
    }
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
        .placeholder(placeholder, P::text_secondary())
        .color(typed.unwrap_or_else(P::text_primary))
        .selection_color(P::text_selection())
}
