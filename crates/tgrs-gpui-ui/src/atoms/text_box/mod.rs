//! Text boxes, on gpui-component's.

use gpui::{App, Div, Entity, Focusable, Pixels, SharedString, Window, div, prelude::*, px};
use gpui_component::input::{Input, InputState, Textarea, TextareaState};

use crate::tokens::{Control, Face, Form, Lettered, NightPalette as P, Outlined, Size, Typeface};

/// Rows the composer grows to before it scrolls.
const COMPOSER_ROWS: usize = 8;

/// Around the text of an underlined field: at its sides, over and under it.
const FIELD_PADDING: [f32; 3] = [3.0, 27.0, 6.0];

/// How a [`text_box`] looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// A field of a form.
    Field,
    /// A field of a form that shows an example of what to type, not what it is for.
    Example,
    /// A field for a secret.
    Secret {
        /// It has a button that shows what is typed.
        reveal: bool,
    },
}

impl Look {
    /// What the field is for is told by itself, and not by its [`InputState`]'s placeholder.
    pub fn tells_purpose(self) -> bool {
        Form::get().underlined
    }
}

/// The height of a line of what is typed.
fn line_height() -> Pixels {
    line_of(&Typeface::input())
}

/// The height of a line in `face`.
fn line_of(face: &Face) -> Pixels {
    face.size * (20.0 / 14.0)
}

/// The font of a field of a form.
fn form_font() -> Face {
    let face = Typeface::input();
    Face {
        size: Form::get().text_size.unwrap_or(face.size),
        ..face
    }
}

/// `input` in `face` in a frame with `radius` and `padding`, unless the theme has others.
fn framed(input: Input, face: Face, radius: Pixels, padding: [Pixels; 2]) -> Div {
    let style = Control::Input.style();
    let [x, y] = style.padding.unwrap_or(padding);
    let input = input
        .appearance(false)
        .text_color(style.foreground.unwrap_or_else(P::text_primary))
        .px(x)
        .py(y)
        .line_height(line_of(&face))
        .h(line_of(&face) + y * 2.0)
        .face(face);
    div()
        .rounded(style.radius.unwrap_or(radius))
        .outlined(&style)
        .bg(style.background.unwrap_or_else(P::surface_elevated))
        .when_some(style.hover, |frame, color| {
            frame.hover(move |frame| frame.bg(color))
        })
        .child(input)
}

/// A field of a form for one line of text, in which `purpose` says what to type.
pub fn text_box(
    state: &Entity<InputState>,
    purpose: impl Into<SharedString>,
    look: Look,
    window: &Window,
    cx: &App,
) -> Div {
    let purpose = purpose.into();
    let input = Input::new(state).aria_label(purpose.clone());
    let input = match look {
        Look::Secret { reveal: true } => input.mask_toggle(),
        Look::Field | Look::Example | Look::Secret { reveal: false } => input,
    };
    if !Form::get().underlined {
        return framed(input, form_font(), Size::radius(), [px(10.0), px(8.0)]);
    }
    let typed = state.read(cx);
    let empty = typed.value().is_empty();
    underlined(
        input,
        purpose,
        look,
        empty,
        typed.focus_handle(cx).is_focused(window),
    )
}

/// Where a field over a line says what it is for, if it does: how far under its top, and how
/// large that is compared to what is typed. It is where the text comes while the field `waits`
/// for it, and over it otherwise; an example is gone then.
fn purpose_at(look: Look, waits: bool) -> Option<(f32, f32)> {
    match look {
        _ if waits => Some((FIELD_PADDING[1], 1.0)),
        Look::Example => None,
        Look::Field | Look::Secret { .. } => Some((6.0, 0.8)),
    }
}

/// `input` over its line, which is thicker when it is `active`: typed in.
fn underlined(input: Input, purpose: SharedString, look: Look, empty: bool, active: bool) -> Div {
    let [side, top, _] = FIELD_PADDING;
    let form = form_font();
    let (line, height) = (line_of(&form), field_height());
    let purpose = purpose_at(look, empty && !active).map(|(y, scale)| {
        let face = Face {
            size: form.size * scale,
            ..form.clone()
        };
        div()
            .absolute()
            .left(px(side))
            .top(px(y))
            .whitespace_nowrap()
            .text_color(P::placeholder())
            .face(face)
            .line_height(line * scale)
            .child(purpose)
    });
    let input = input
        .appearance(false)
        .text_color(P::text_primary())
        .px(px(side))
        .pt(px(top))
        .pb(height - px(top) - line)
        .line_height(line)
        .face(form);
    // Its own `h` is only for more lines
    let input = Styled::h(input, height);
    over_line(active).children(purpose).child(input)
}

/// The height of a field over its line, the same in every font of a size.
fn field_height() -> Pixels {
    let [_, top, bottom] = FIELD_PADDING;
    px(top) + form_font().size * 1.75 + px(bottom)
}

/// A field with nothing but its line.
fn over_line(active: bool) -> Div {
    let (height, color) = if active {
        (2.0, P::field_line_active())
    } else {
        (1.0, P::field_line())
    };
    let line = div().absolute().left_0().right_0().bottom_0();
    div()
        .relative()
        .w_full()
        .flex_shrink_0()
        .h(field_height())
        .child(line.h(px(height)).bg(color))
}

/// The round search box.
pub fn search_box(state: &Entity<InputState>) -> Div {
    let padding = [px(14.0), px(6.0)];
    framed(Input::new(state), Typeface::input(), Size::pill(), padding)
}

/// A [`composer`]'s state: it grows with its text, and Enter sends.
pub fn composer_state(state: TextareaState) -> TextareaState {
    state.auto_grow(1, COMPOSER_ROWS).submit_on_enter(true)
}

/// Where a message is written: nothing around it to see, unless the theme gives text boxes a
/// background or a border.
pub fn composer(state: &Entity<TextareaState>) -> Div {
    let style = Control::Input.style();
    let text = Textarea::new(state)
        .appearance(false)
        .text_color(style.foreground.unwrap_or_else(P::text_primary))
        .face(Typeface::input())
        .line_height(line_height());
    let framed = style.background.is_some() || style.line().is_some();
    div()
        .when(framed, |frame| {
            let [x, y] = style.padding.unwrap_or_default();
            frame
                .px(x)
                .py(y)
                .rounded(style.radius.unwrap_or_else(Size::radius))
                .outlined(&style)
                .when_some(style.background, Styled::bg)
        })
        .child(text)
}

#[cfg(test)]
mod tests;
