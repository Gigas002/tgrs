//! A box over everything else in the window, for something to choose or to answer.

use rune::{El, ScrollSpec, col, el, row};

use crate::{
    atoms::{
        button::pressable,
        label::{strong, strong_line},
    },
    tokens::{NightPalette as P, Size, Typeface},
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
    title: impl Into<String>,
    search: Option<El>,
    body: impl IntoIterator<Item = El>,
    buttons: impl IntoIterator<Item = El>,
) -> El {
    let title = strong_line(title, Typeface::scaled(16.0, 22.0), P::text_primary());
    let bar = |height| row().w_full().h(height).shrink_by(0.0).items_center();
    let line = || el().w_full().h(1.0).shrink_by(0.0).fill(P::border());
    let searched = search.is_some();
    let search = search.map(|search| bar(SEARCH).child(search));
    let body = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .py(12.0)
        .scroll(ScrollSpec::default())
        .children(body);
    col()
        .radius(RADIUS)
        .clip_x()
        .clip_y()
        .fill(P::surface())
        .child(bar(TITLE).px(24.0).child(title))
        .children(search)
        .children(searched.then(line))
        .child(body)
        .child(line())
        .child(
            bar(BUTTONS)
                .justify_end()
                .px(12.0)
                .gap(Size::sm())
                .children(buttons),
        )
}

/// A button of a [`dialog`], and of a page where Telegram Desktop has the same one.
pub fn dialog_button(label: impl Into<String>) -> El {
    let label = strong(label, Typeface::scaled(14.0, 20.0), P::accent_text());
    pressable(row().h(34.0).px(15.0).radius(Size::radius()).center())
        .fill(P::surface_elevated().alpha(0.0))
        .hover_fill(P::surface_elevated())
        .child(label)
}

/// `dialog` in the middle of the window, over all of it, which is darker behind it.
pub fn over_window(dialog: El) -> El {
    col()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .fill(P::dim())
        .child(dialog)
}
