//! What there is while messages are selected: a mark beside each, and the buttons for them.

use rune::{El, el, row};

use crate::{
    atoms::{
        button::pressable,
        label::strong,
        ripple::{ripple, ripple_corners},
    },
    icons::icon,
    tokens::{NightPalette as P, Size},
};

/// The mark at the right of a message, whose bubble ends `above` the bottom of what this is put
/// in: with the SVG `picked` in it if it is selected.
pub fn check(picked: Option<&'static str>, above: f32) -> El {
    let (size, line) = (Size::check_size(), Size::check_line_width());
    // The line is on the edge of the circle
    let (whole, out) = (size + line, line / 2.0);
    let behind = match picked {
        Some(_) => P::check_on(),
        None => P::check_bg(),
    };
    let mark = picked.map(|path| icon(path, size, P::check_mark()));
    let circle = el().size(whole, whole).radius(whole / 2.0).fill(behind);
    let circle = circle.border(line, P::check_line()).center().children(mark);
    let (right, bottom) = (Size::check_right() - out, Size::check_bottom() - out);
    circle.pin(None, None, Some(right), Some(bottom + above))
}

/// A button for the selected messages, `count` of them: whether it is the first and the last.
pub fn selection_button(label: &str, count: &str, [first, last]: [bool; 2]) -> El {
    let corner = |outer: bool| {
        if outer {
            Size::selection_outer_radius()
        } else {
            Size::selection_radius()
        }
    };
    let [left, right] = [first, last].map(corner);
    let text = |words: &str, color| strong(words, Size::selection_text(), color);
    let inside = row()
        .items_center()
        .gap(Size::selection_count_gap())
        .child(text(label, P::on_accent()))
        .child(text(count, P::selection_count()));
    let corners = [left, right, right, left];
    let place = button(Size::selection_padding())
        .corners(corners)
        .fill(P::button())
        .hover_fill(P::button_hover());
    ripple_corners(place, P::button_ripple(), corners).child(inside)
}

/// The button to select none.
pub fn selection_cancel(label: &str) -> El {
    let label = strong(label, Size::selection_text(), P::accent_text());
    let radius = Size::selection_radius();
    let place = button(Size::selection_cancel_padding())
        .radius(radius)
        .hover_fill(P::surface_hover());
    ripple(place, P::dialog_ripple(), radius).child(label)
}

fn button(padding: f32) -> El {
    let place = el().h(Size::selection_height()).px(padding);
    pressable(place.center().shrink_by(0.0))
}
