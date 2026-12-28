//! Text boxes. What is typed belongs to the caller, who gets it back changed.

use std::ops::Range;

use egui::{
    Context, CornerRadius, Frame, Id, Key, KeyboardShortcut, Margin, Modifiers, Response,
    ScrollArea, TextEdit, Ui,
    text::{CCursor, CCursorRange},
    widgets::text_edit::TextEditState,
};

use super::label::styled;
use crate::tokens::{NightPalette as P, Typeface};

/// Rows the composer grows to before it scrolls.
const COMPOSER_ROWS: f32 = 8.0;
/// Space beside the composer's text.
const COMPOSER_MARGIN: i8 = 4;

/// How a [`text_box`] looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// A field of a form.
    Field,
    /// The round search box.
    Search,
    /// A field that hides what is typed.
    Secret,
}

/// One line of text called `id`, as wide as there is space.
pub fn text_box(
    ui: &mut Ui,
    id: Id,
    value: &mut String,
    placeholder: &str,
    look: Look,
) -> Response {
    let (radius, margin) = match look {
        Look::Search => (18, Margin::symmetric(14, 7)),
        Look::Field | Look::Secret => (8, Margin::symmetric(10, 8)),
    };
    let frame = Frame::new()
        .fill(P::surface_elevated())
        .corner_radius(CornerRadius::same(radius))
        .inner_margin(margin);
    TextEdit::singleline(value)
        .id(id)
        .font(Typeface::input())
        .hint_text(styled(placeholder, Typeface::input(), P::text_secondary()))
        .password(look == Look::Secret)
        .frame(frame)
        .desired_width(f32::INFINITY)
        .show(ui)
        .response
        .response
}

/// How high a [`composer`] holding `value` is when `width` wide.
pub fn composer_height(ui: &Ui, value: &str, width: f32) -> f32 {
    let font = Typeface::input();
    let row = ui.fonts_mut(|fonts| fonts.row_height(&font));
    let galley = ui.painter().layout(
        value.to_owned(),
        font,
        P::text_primary(),
        width - 2.0 * f32::from(COMPOSER_MARGIN),
    );
    galley.size().y.clamp(row, row * COMPOSER_ROWS)
}

/// Where a message is written, in all the space there is ([`composer_height`]); a new line
/// starts with `Shift+Enter` only.
pub fn composer(ui: &mut Ui, id: Id, value: &mut String, placeholder: &str) -> Response {
    ScrollArea::vertical()
        .id_salt((id, "scroll"))
        .min_scrolled_height(0.0)
        .show(ui, |ui| {
            TextEdit::multiline(value)
                .id(id)
                .font(Typeface::input())
                .hint_text(styled(placeholder, Typeface::input(), P::text_secondary()))
                .frame(Frame::NONE)
                .margin(Margin::symmetric(COMPOSER_MARGIN, 0))
                .desired_rows(1)
                .desired_width(f32::INFINITY)
                .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter))
                .show(ui)
                .response
                .response
        })
        .inner
}

/// The selected bytes of `value` in the text box `id`; its end when it was never used.
pub fn selection(ctx: &Context, id: Id, value: &str) -> Range<usize> {
    let selected = TextEditState::load(ctx, id).and_then(|state| state.cursor.char_range());
    let Some(range) = selected else {
        return value.len()..value.len();
    };
    let [start, end] = range.sorted_cursors();
    byte_at(value, start.index.0)..byte_at(value, end.index.0)
}

/// Selects these bytes of `value` in the text box `id`.
pub fn select(ctx: &Context, id: Id, value: &str, range: Range<usize>) {
    let mut state = TextEditState::load(ctx, id).unwrap_or_default();
    let [start, end] = [range.start, range.end].map(|at| CCursor::new(char_at(value, at)));
    state
        .cursor
        .set_char_range(Some(CCursorRange::two(start, end)));
    state.store(ctx, id);
}

/// The byte where character `at` of `text` starts.
pub(crate) fn byte_at(text: &str, at: usize) -> usize {
    text.char_indices().nth(at).map_or(text.len(), |(i, _)| i)
}

/// How many characters `text` has before byte `at`.
pub(crate) fn char_at(text: &str, at: usize) -> usize {
    text[..text.floor_char_boundary(at)].chars().count()
}

#[cfg(test)]
mod tests;
