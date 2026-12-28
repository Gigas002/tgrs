//! Text boxes. What is typed belongs to the caller, who gets it back changed.

use std::ops::Range;

use egui::{
    Color32, Context, Frame, Id, Key, KeyboardShortcut, Margin, Modifiers, Response, ScrollArea,
    TextEdit, Ui,
    text::{CCursor, CCursorRange},
    vec2,
    widgets::text_edit::TextEditState,
};

use super::label::styled;
use crate::tokens::{Control, NightPalette as P, Size, Typeface};

/// Rows the composer grows to before it scrolls.
const COMPOSER_ROWS: f32 = 8.0;

/// Around the composer: nothing to see, unless the theme gives text boxes a background or a
/// border.
fn composer_frame() -> Frame {
    let style = Control::Input.style();
    if style.background.is_none() && style.stroke().is_empty() {
        return Frame::new().inner_margin(Margin::symmetric(4, 0));
    }
    Frame::new()
        .fill(style.background.unwrap_or(Color32::TRANSPARENT))
        .stroke(style.stroke())
        .corner_radius(style.radius.unwrap_or_else(Size::radius))
        .inner_margin(style.padding.unwrap_or(vec2(10.0, 7.0)))
}

/// The color of what is typed.
fn typed_color() -> Color32 {
    let own = Control::Input.style().foreground;
    own.unwrap_or_else(P::text_primary)
}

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
        Look::Search => (Size::pill(), vec2(14.0, 7.0)),
        Look::Field | Look::Secret => (Size::radius(), vec2(10.0, 8.0)),
    };
    let style = Control::Input.style();
    let hovered = ui.ctx().read_response(id).is_some_and(|r| r.hovered());
    let fill = style.background.unwrap_or_else(P::surface_elevated);
    let frame = Frame::new()
        .fill(style.hover.filter(|_| hovered).unwrap_or(fill))
        .stroke(style.stroke())
        .corner_radius(style.radius.unwrap_or(radius))
        .inner_margin(style.padding.unwrap_or(margin));
    TextEdit::singleline(value)
        .id(id)
        .font(Typeface::input())
        .text_color(typed_color())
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
    let around = composer_frame().total_margin().sum();
    let font = Typeface::input();
    let row = ui.fonts_mut(|fonts| fonts.row_height(&font));
    let galley = ui
        .painter()
        .layout(value.to_owned(), font, P::text_primary(), width - around.x);
    galley.size().y.clamp(row, row * COMPOSER_ROWS) + around.y
}

/// Where a message is written, in all the space there is ([`composer_height`]); a new line
/// starts with `Shift+Enter` only.
pub fn composer(ui: &mut Ui, id: Id, value: &mut String, placeholder: &str) -> Response {
    let area = ScrollArea::vertical()
        .id_salt((id, "scroll"))
        .min_scrolled_height(0.0);
    let framed = composer_frame().show(ui, |ui| {
        area.show(ui, |ui| {
            TextEdit::multiline(value)
                .id(id)
                .font(Typeface::input())
                .hint_text(styled(placeholder, Typeface::input(), P::text_secondary()))
                .frame(Frame::NONE)
                .margin(Margin::ZERO)
                .text_color(typed_color())
                .desired_rows(1)
                .desired_width(f32::INFINITY)
                .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter))
                .show(ui)
                .response
                .response
        })
        .inner
    });
    framed.inner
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
