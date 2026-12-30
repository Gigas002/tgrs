//! A box over everything else in the window, for something to choose or to answer.

use gpui::{AnyElement, App, Div, ElementId, SharedString, Stateful, div, prelude::*, px};
use gpui_component::{button::Button, scroll::ScrollableElement};

use crate::{
    atoms::button::quiet_button,
    tokens::{Lettered, NightPalette as P, Typeface},
};

/// The corners of a box.
const RADIUS: f32 = 8.0;
/// Height of its title.
const TITLE: f32 = 48.0;
/// Height of the search under it.
const SEARCH: f32 = 44.0;
/// Height of the line of buttons under everything.
const BUTTONS: f32 = 54.0;

/// A box with a `title`, a `search` of what is in it, the `body`, which is scrolled where it
/// is too long, and `buttons`. How large it is, is the caller's to say.
pub fn dialog(
    title: impl Into<SharedString>,
    search: Option<AnyElement>,
    body: impl IntoIterator<Item = AnyElement>,
    buttons: impl IntoIterator<Item = Button>,
) -> Div {
    let bar = |height| {
        let bar = div().w_full().h(px(height)).flex_shrink_0();
        bar.flex().items_center()
    };
    let line = || div().w_full().h(px(1.0)).flex_shrink_0().bg(P::border());
    let title = bar(TITLE)
        .px(px(24.0))
        .overflow_hidden()
        .whitespace_nowrap()
        .face(Typeface::scaled(16.0, 22.0).bold())
        .text_color(P::text_primary())
        .child(title.into());
    let searched = search.is_some();
    let body = div()
        .id("dialog-body")
        .size_full()
        .overflow_y_scrollbar()
        .py(px(12.0))
        .flex()
        .flex_col()
        .children(body);
    let buttons = bar(BUTTONS)
        .justify_end()
        .px(px(12.0))
        .gap(px(8.0))
        .children(buttons);
    div()
        .flex()
        .flex_col()
        .rounded(px(RADIUS))
        .overflow_hidden()
        .bg(P::surface())
        .occlude()
        .child(title)
        .children(search.map(|search| bar(SEARCH).child(search)))
        .children(searched.then(line))
        .child(div().flex_1().min_h_0().child(body))
        .child(line())
        .child(buttons)
}

/// A button of a [`dialog`], and of a page where Telegram Desktop has the same one.
pub fn dialog_button(id: impl Into<ElementId>, label: impl Into<SharedString>, cx: &App) -> Button {
    let font = Typeface::scaled(14.0, 20.0).bold();
    quiet_button(id, label, font, px(15.0), cx).h(px(34.0))
}

/// `dialog` in the middle of the window, over all of it, which is darker behind it.
pub fn over_window(id: impl Into<ElementId>, dialog: impl IntoElement) -> Stateful<Div> {
    div()
        .id(id)
        .absolute()
        .inset_0()
        .occlude()
        .bg(P::dim())
        .flex()
        .items_center()
        .justify_center()
        .child(dialog)
}
