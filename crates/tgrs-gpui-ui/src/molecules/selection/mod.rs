//! What there is while messages are selected: a mark beside each, and the buttons for them.

use gpui::{Corners, Div, ElementId, Pixels, SharedString, Stateful, div, prelude::*, px};

use crate::{
    atoms::{
        button::icon,
        label::line,
        ripple::{ripple, ripple_corners},
    },
    tokens::{Face, NightPalette as P, Size},
};

/// How far beside its place a mark comes from.
const BESIDE: Pixels = px(15.0);

/// The mark at the right of a message, whose bubble ends `above` the bottom of what this is put
/// in, which has to be `relative`: with the SVG `picked` in it if it is selected. So much `part` of
/// it has come, from 0 to 1.
pub fn check(picked: Option<&'static str>, above: Pixels, part: f32) -> Div {
    let (size, line) = (Size::check_size(), Size::check_line_width());
    // The line is on the edge of the circle
    let out = line / 2.0;
    let behind = match picked {
        Some(_) => P::check_on(),
        None => P::check_bg(),
    };
    div()
        .absolute()
        .right(Size::check_right() - out - BESIDE * (1.0 - part))
        .bottom(Size::check_bottom() - out + above)
        .size(size + line)
        .opacity(part)
        .rounded_full()
        .bg(behind)
        .border(line)
        .border_color(P::check_line())
        .flex()
        .items_center()
        .justify_center()
        .children(picked.map(|path| icon(path, size.into(), P::check_mark()).flex_shrink_0()))
}

/// The font of the buttons.
fn face() -> Face {
    Face::from(Size::selection_text()).bold()
}

/// A button for the selected messages, `count` of them: whether it is the first and the last.
pub fn selection_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    count: impl Into<SharedString>,
    [first, last]: [bool; 2],
) -> Stateful<Div> {
    let corner = |outer: bool| {
        if outer {
            Size::selection_outer_radius()
        } else {
            Size::selection_radius()
        }
    };
    let [left, right] = [first, last].map(corner);
    let corners = Corners {
        top_left: left,
        top_right: right,
        bottom_right: right,
        bottom_left: left,
    };
    button(id, Size::selection_padding())
        .gap(Size::selection_count_gap())
        .rounded_l(left)
        .rounded_r(right)
        .bg(P::button())
        .hover(|button| button.bg(P::button_hover()))
        .children(ripple_corners(P::button_ripple(), corners))
        .child(line(label, face(), P::on_accent()))
        .child(line(count, face(), P::selection_count()))
}

/// The button to select none.
pub fn selection_cancel(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    button(id, Size::selection_cancel_padding())
        .rounded(Size::selection_radius())
        .hover(|button| button.bg(P::surface_hover()))
        .children(ripple(P::dialog_ripple(), Size::selection_radius()))
        .child(line(label, face(), P::accent_text()))
}

fn button(id: impl Into<ElementId>, padding: Pixels) -> Stateful<Div> {
    div()
        .id(id)
        .flex_shrink_0()
        .h(Size::selection_height())
        .px(padding)
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
}
