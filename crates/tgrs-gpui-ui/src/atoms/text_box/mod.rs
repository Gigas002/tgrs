//! Text boxes, on gpui-component's.

use gpui::{Div, Entity, Pixels, div, prelude::*, px};
use gpui_component::input::{Input, InputState, Textarea, TextareaState};

use crate::tokens::{Control, Lettered, NightPalette as P, Outlined, Size, Typeface};

/// Rows the composer grows to before it scrolls.
const COMPOSER_ROWS: usize = 8;

/// The height of a line of what is typed.
fn line_height() -> Pixels {
    Typeface::input().size * (20.0 / 14.0)
}

/// `input` in a frame with `radius` and `padding`, unless the theme has others.
fn framed(input: Input, radius: Pixels, padding: [Pixels; 2]) -> Div {
    let style = Control::Input.style();
    let [x, y] = style.padding.unwrap_or(padding);
    let input = input
        .appearance(false)
        .text_color(style.foreground.unwrap_or_else(P::text_primary))
        .px(x)
        .py(y)
        .face(Typeface::input())
        .line_height(line_height())
        .h(line_height() + y * 2.0);
    div()
        .rounded(style.radius.unwrap_or(radius))
        .outlined(&style)
        .bg(style.background.unwrap_or_else(P::surface_elevated))
        .when_some(style.hover, |frame, color| {
            frame.hover(move |frame| frame.bg(color))
        })
        .child(input)
}

/// One line of text.
pub fn text_box(state: &Entity<InputState>) -> Div {
    sign_in_box(state, false)
}

/// The round search box.
pub fn search_box(state: &Entity<InputState>) -> Div {
    framed(Input::new(state), Size::pill(), [px(14.0), px(6.0)])
}

/// A one-time code, a phone number or a password; `secret` hides what is typed and offers
/// to show it.
pub fn sign_in_box(state: &Entity<InputState>, secret: bool) -> Div {
    let input = Input::new(state);
    let input = if secret { input.mask_toggle() } else { input };
    framed(input, Size::radius(), [px(10.0), px(8.0)])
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
