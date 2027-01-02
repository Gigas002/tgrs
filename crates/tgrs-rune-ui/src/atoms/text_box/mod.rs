//! Text boxes over an editor of the caller, who binds it with `on_edit`.

use rune::{Align, El, TextEdit, el, row, text_input, tok::TextStyle};

use super::{
    button::pressable,
    label::{line, text},
};
use crate::{
    icons::icon,
    tokens::{Control, Form, NightPalette as P, Size, Style, Typeface},
};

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
    /// A narrow field of a form with its text in the middle, before the one it belongs to. What
    /// it is for is only said to screen readers.
    Short,
    /// The field after a [`Self::Short`] one. With a line under it, it doesn't show what it is
    /// for either.
    AfterShort,
    /// The round search box.
    Search,
    /// Only the text, on what the caller draws.
    Bare,
    /// Nothing at all: the caller shows what is typed.
    Unseen,
    /// A field for a secret, which can't be copied from it.
    Secret {
        /// What is typed can be read.
        shown: bool,
    },
}

impl Look {
    /// It has a line under it, which [`underlined`] draws.
    pub fn is_underlined(self) -> bool {
        !matches!(self, Self::Search | Self::Bare | Self::Unseen) && Form::get().underlined
    }
}

/// One line of text, as wide as there is space.
pub fn text_box(edit: &TextEdit, placeholder: &str, look: Look) -> El {
    let input = match look {
        Look::Search => boxed(
            field(edit, placeholder),
            Size::pill(),
            [Size::search_x(), Size::search_y()],
        ),
        Look::Bare => field(edit, placeholder)
            .single_line()
            .w_full()
            .shrink()
            .no_focus_ring(),
        Look::Unseen => {
            let nothing = P::text_primary().alpha(0.0);
            field(edit, "")
                .label(placeholder)
                .single_line()
                .w_full()
                .shrink()
                .no_focus_ring()
                .color(nothing)
                .caret_color(nothing)
                .selection_color(nothing)
        }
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
        Look::Short => input.align(Align::Center),
        Look::Field
        | Look::Example
        | Look::AfterShort
        | Look::Search
        | Look::Bare
        | Look::Unseen => input,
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
    let [side, top, _] = FIELD_PADDING;
    let form = form_font();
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
    let shown = match look {
        Look::Short | Look::AfterShort => false,
        Look::Example => waits,
        Look::Field | Look::Search | Look::Bare | Look::Unseen | Look::Secret { .. } => true,
    };
    let field = over_line(field, active).children(shown.then_some(purpose));
    match look {
        Look::AfterShort => field.px(side + 9.0),
        _ => field,
    }
}

/// `content` of a field, as high in every font size as it is in the usual one, over its line.
fn over_line(content: El, active: bool) -> El {
    let [side, top, bottom] = FIELD_PADDING;
    let row = form_font().size * 1.75;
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
        .child(content)
        .child(line.pin(Some(0.0), None, Some(0.0), Some(0.0)).inert())
}

/// A field of a form that isn't typed in: a press opens something to choose from, and it shows
/// what was chosen. The SVG at `arrow` tells it from the others.
pub fn select(chosen: impl Into<String>, arrow: &str) -> El {
    /// Width of the arrow's picture, over a line and in a box.
    const ARROW: [f32; 2] = [22.0, 16.0];

    let chosen = line(chosen, form_font(), P::text_primary());
    let arrow = |size| icon(arrow, size, P::text_secondary());
    let field = if Form::get().underlined {
        let size = ARROW[0];
        let arrow = arrow(size).pin(None, Some(30.0), Some(3.0), None);
        over_line(chosen.pr(size), false).child(arrow)
    } else {
        let field = row()
            .w_full()
            .items_center()
            .gap(Size::sm())
            .px(10.0)
            .py(8.0)
            .radius(Size::radius())
            .fill(P::surface_elevated());
        let field = Control::Input.style().on(field);
        field.child(chosen.grow(1.0)).child(arrow(ARROW[1]))
    };
    pressable(field)
}

/// Where a message is written: grows with its text; `Shift+Enter` starts a new line.
pub fn composer(edit: &TextEdit, placeholder: &str) -> El {
    let row = Typeface::input().size * 1.43;
    let style = Control::Input.style();
    // On the composer's panel, unless the theme says more
    let [x, y] = style
        .padding
        .unwrap_or(match (style.background, style.line()) {
            (None, None) => [Size::composer_text(), 6.0],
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
    let typed = typed.unwrap_or_else(P::text_primary);
    let caret = Some(P::caret()).filter(|caret| caret.a > 0.0);
    text_input(edit, Typeface::input())
        .label(placeholder)
        .placeholder(placeholder, P::placeholder())
        .color(typed)
        .caret_color(caret.unwrap_or(typed))
        .selection_color(P::text_selection())
}
