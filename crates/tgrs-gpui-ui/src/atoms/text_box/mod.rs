//! Text boxes, on gpui-component's.

use gpui::{Entity, prelude::*, px};
use gpui_component::input::{Input, InputState, Textarea, TextareaState};

use crate::tokens::{Lettered, NightPalette, Typeface};

/// Rows the composer grows to before it scrolls.
const COMPOSER_ROWS: usize = 8;

/// One line of text.
pub fn text_box(state: &Entity<InputState>) -> Input {
    Input::new(state)
        .bordered(false)
        .focus_bordered(false)
        .bg(NightPalette::surface_elevated())
        .face(Typeface::input())
}

/// The round search box.
pub fn search_box(state: &Entity<InputState>) -> Input {
    text_box(state).rounded(px(18.)).px(px(14.))
}

/// A one-time code, a phone number or a password; `secret` hides what is typed and offers
/// to show it.
pub fn sign_in_box(state: &Entity<InputState>, secret: bool) -> Input {
    let input = text_box(state);
    if secret { input.mask_toggle() } else { input }
}

/// A [`composer`]'s state: it grows with its text, and Enter sends.
pub fn composer_state(state: TextareaState) -> TextareaState {
    state.auto_grow(1, COMPOSER_ROWS).submit_on_enter(true)
}

/// Where a message is written.
pub fn composer(state: &Entity<TextareaState>) -> Textarea {
    Textarea::new(state)
        .appearance(false)
        .face(Typeface::input())
}
