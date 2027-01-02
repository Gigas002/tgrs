//! The lines about a message that is somewhere else: the one replied to or edited over the
//! text being written, and the pinned ones.

use gpui::{AnyElement, App, Div, ElementId, Pixels, SharedString, div, prelude::*, px};
use gpui_component::button::Button;

use crate::{
    atoms::{
        button::{PanelButton, PanelLook, icon, panel_button},
        label::line,
    },
    tokens::{Face, NightPalette as P, Size},
};

#[cfg(test)]
mod tests;

/// How many parts of a pinned message's bar are seen at once.
const SHOWN_PARTS: usize = 4;
/// How strong the color of those of the others is.
const OTHER_PART: f32 = 1.0 / 3.0;

/// `title` over what the message says, with `gap` between them.
fn strip_words(title: impl Into<SharedString>, says: impl Into<SharedString>, gap: Pixels) -> Div {
    let face = Face::from(Size::strip_text());
    let says = Some(says.into()).filter(|says| !says.is_empty());
    let says = says.map(|says| line(says, face.clone(), P::strip_text()));
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(gap)
        .child(line(title, face.bold(), P::accent_text()))
        .children(says)
}

/// The button of a line, with the SVG at `path` drawn `size` wide; it takes the same room
/// whatever that is.
pub fn strip_button(
    id: impl Into<ElementId>,
    path: &'static str,
    size: Pixels,
    cx: &App,
) -> Button {
    let button = PanelButton {
        icon: Some(path),
        color: Some(P::strip_button()).filter(|color| color.a > 0.0),
        ..PanelButton::default()
    };
    let room = Size::strip_button() + Size::strip_button_padding() * 2.0;
    let look = PanelLook {
        icon: size,
        padding: [((room - size) / 2.0).max(px(0.0)); 2],
    };
    panel_button(id, button, look, cx)
}

/// The line over the text being written: `title` over what the message says, with the SVG at
/// `path` before them if the theme has it there, and `button` after.
pub fn banner(
    path: &'static str,
    title: impl Into<SharedString>,
    says: impl Into<SharedString>,
    button: Button,
) -> Div {
    let size = Size::banner_icon();
    let mark = (size > px(0.0)).then(|| {
        let mark = icon(path, size.into(), P::strip_icon());
        mark.mr(Size::banner_icon_gap() - Size::banner_gap())
    });
    let words = strip_words(title, says, Size::banner_line_gap());
    let whole = div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .pl(Size::banner_left())
        .pr(Size::banner_right())
        .py(Size::banner_y())
        .gap(Size::banner_gap())
        .bg(P::surface())
        .children(mark)
        .child(words.pb(Size::strip_bottom()))
        .child(button);
    match Size::banner_height() {
        height if height > px(0.0) => whole.h(height),
        _ => whole,
    }
}

/// One of the pinned messages in `place`: `title` over what it says, after `bar` and before
/// `button`.
pub fn pinned(
    place: Div,
    bar: AnyElement,
    title: impl Into<SharedString>,
    says: impl Into<SharedString>,
    button: Button,
) -> Div {
    let marked = div()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .pb(Size::strip_bottom())
        .gap(Size::pinned_bar_gap())
        .child(bar)
        .child(strip_words(title, says, Size::pinned_line_gap()));
    place
        .pl(Size::pinned_left())
        .pr(Size::pinned_right())
        .gap(Size::pinned_gap())
        .bg(P::pinned_bg())
        .hover(|strip| strip.bg(P::surface_hover()))
        .cursor_pointer()
        .child(marked)
        .child(button)
}

/// The bar beside a pinned message.
pub fn pinned_bar() -> Div {
    let width = Size::pinned_bar();
    let bar = bar_part(width, Size::pinned_bar_height());
    bar.rounded((width / 2.0).max(px(2.0)))
}

fn bar_part(width: Pixels, height: Pixels) -> Div {
    div().w(width).h(height).flex_shrink_0().bg(P::pinned_bar())
}

/// The bar beside a pinned message with a part for each of `count`, from the oldest at the top;
/// that of the shown one, the `shown`th from there, stands out. Four fit.
pub fn pinned_bar_of(shown: usize, count: usize) -> Div {
    let [width, height] = [Size::pinned_bar(), Size::pinned_bar_height()].map(f32::from);
    let BarParts { size, scrolled } = BarParts::new(shown, count, height, width);
    let parts = (0..count).filter_map(|at| {
        let top = at as f32 * (size + width) - scrolled;
        let seen = top < height && top + size > 0.0;
        let part = bar_part(px(width), px(size)).rounded(px(width / 2.0));
        let part = if at == shown {
            part
        } else {
            part.opacity(OTHER_PART)
        };
        seen.then(|| part.absolute().left_0().top(px(top)))
    });
    div()
        .relative()
        .w(px(width))
        .h(px(height))
        .flex_shrink_0()
        .overflow_hidden()
        .children(parts)
}

/// Where the parts of a bar are.
#[derive(Debug, PartialEq)]
struct BarParts {
    /// The height of each.
    size: f32,
    /// How far they are up.
    scrolled: f32,
}

impl BarParts {
    /// `count` parts `gap` apart in a bar `height` high, of which the `shown`th is in view,
    /// in the middle if there are others on both sides.
    fn new(shown: usize, count: usize, height: f32, gap: f32) -> Self {
        let fitting = count.clamp(1, SHOWN_PARTS) as f32;
        let size = (height - (fitting - 1.0) * gap) / fitting;
        let all = count as f32 * (size + gap) - gap;
        let middle = shown as f32 * (size + gap) - (height - size) / 2.0;
        Self {
            size,
            scrolled: middle.min(all - height).max(0.0),
        }
    }
}
