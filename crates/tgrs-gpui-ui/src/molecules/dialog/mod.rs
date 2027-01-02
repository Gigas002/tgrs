//! A box over everything else in the window, for something to choose or to answer.

use gpui::{
    AnyElement, App, Div, ElementId, KeyBinding, Rgba, Role, SharedString, Stateful, Toggled, div,
    point, prelude::*, px,
};
use gpui_component::{button::Button, scroll::ScrollableElement};

use crate::{
    atoms::{
        button::{icon, quiet_button},
        ripple::ripple_at,
    },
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

/// The key context of a [`question`], which has the focus.
pub const QUESTION: &str = "Question";

/// What a key does in a [`question`].
#[derive(Clone, Copy, PartialEq, Eq, Debug, gpui::Action)]
#[action(namespace = tgrs_question, no_json)]
pub enum Answer {
    /// Says yes.
    Yes,
    /// Checks what there is to check, or unchecks it.
    Check,
    /// Nothing: it would go to what is behind the box.
    Nothing,
}

/// The keys of a question.
pub fn keys() -> impl Iterator<Item = KeyBinding> {
    const KEYS: [(&str, Answer); 4] = [
        ("enter", Answer::Yes),
        ("space", Answer::Check),
        ("tab", Answer::Nothing),
        ("shift-tab", Answer::Nothing),
    ];
    let bind = |(chord, answer)| KeyBinding::new(chord, answer, Some(QUESTION));
    KEYS.into_iter().map(bind)
}

/// A question in a box: the `text` of it, `check` under that if there is something to choose,
/// and `buttons`, the last of which says yes.
pub fn question(
    text: &str,
    check: Option<Stateful<Div>>,
    buttons: impl IntoIterator<Item = Button>,
) -> Div {
    /// How wide it is.
    const WIDTH: f32 = 320.0;
    /// Between the text and what is to be checked.
    const GAP: f32 = 20.0;

    let words = div()
        .w_full()
        .px(px(24.0))
        .pt(px(22.0))
        .pb(px(8.0))
        .flex()
        .flex_col()
        .gap(px(GAP))
        .face(Typeface::scaled(14.0, 22.0))
        .text_color(P::text_primary())
        .child(div().child(SharedString::from(text.to_owned())))
        .children(check);
    let buttons = div()
        .w_full()
        .h(px(BUTTONS))
        .flex()
        .items_center()
        .justify_end()
        .px(px(10.0))
        .gap(px(6.0))
        .children(buttons);
    div()
        .w(px(WIDTH))
        .rounded(px(RADIUS))
        .bg(P::surface())
        .occlude()
        .key_context(QUESTION)
        .child(words)
        .child(buttons)
}

/// Something to check in a [`question`], with the SVG `mark` in it if it is.
pub fn checkbox(
    id: impl Into<ElementId>,
    label: &str,
    mark: Option<&'static str>,
) -> Stateful<Div> {
    const SIZE: f32 = 22.0;
    /// How far a wave goes over the square.
    const AROUND: f32 = 8.0;

    let square = div()
        .size(px(SIZE))
        .flex_shrink_0()
        .rounded(px(3.0))
        .flex()
        .items_center()
        .justify_center();
    let square = match mark {
        Some(path) => square
            .bg(P::accent())
            .child(icon(path, 18.0, P::on_accent())),
        None => square.border_2().border_color(P::dialog_check()),
    };
    let label = SharedString::from(label.to_owned());
    let words = div().flex_1().min_w_0().child(label.clone());
    let at = point(px(-AROUND), px(-AROUND));
    let waves = ripple_at(P::ripple(), at, px(SIZE + 2.0 * AROUND));
    div()
        .id(id)
        .role(Role::CheckBox)
        .aria_label(label)
        .aria_toggled(Toggled::from(mark.is_some()))
        .w_full()
        .flex()
        .gap(px(12.0))
        .cursor_pointer()
        .children(waves)
        .child(square)
        .child(words)
}

/// A button of a [`dialog`], and of a page where Telegram Desktop has the same one.
pub fn dialog_button(id: impl Into<ElementId>, label: impl Into<SharedString>, cx: &App) -> Button {
    let colors = [P::accent_text(), P::dialog_hover(), P::dialog_ripple()];
    sized(id, label, colors, cx)
}

/// A button of a [`question`] that destroys something.
pub fn danger_button(id: impl Into<ElementId>, label: impl Into<SharedString>, cx: &App) -> Button {
    let colors = [P::danger(), P::dialog_danger_hover(), P::danger_ripple()];
    sized(id, label, colors, cx)
}

/// A button of a box, in these `colors`: of its label, behind that under the pointer, and of the
/// wave a press makes.
fn sized(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    colors: [Rgba; 3],
    cx: &App,
) -> Button {
    let font = Typeface::scaled(14.0, 20.0).bold();
    quiet_button(id, label, font, colors, px(15.0), cx).h(px(34.0))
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
