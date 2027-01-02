//! A box over everything else in the window, for something to choose or to answer.

use rune::{Color, El, ScrollSpec, col, el, row};

use crate::{
    atoms::{
        button::pressable,
        label::{paragraph, strong, strong_line},
        ripple::{ripple, ripple_at},
    },
    icons::icon,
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

/// A question in a box: the `text` of it, `check` under that if there is something to choose,
/// and `buttons`, the last of which says yes.
pub fn question(
    text: impl Into<String>,
    check: Option<El>,
    buttons: impl IntoIterator<Item = El>,
) -> El {
    /// How wide it is.
    const WIDTH: f32 = 320.0;
    /// Between the text and what is to be checked.
    const GAP: f32 = 20.0;

    let text = paragraph(text, Typeface::scaled(14.0, 22.0), P::text_primary());
    let words = col().w_full().px(24.0).pt(22.0).pb(8.0).gap(GAP);
    let buttons = row()
        .w_full()
        .h(BUTTONS)
        .items_center()
        .justify_end()
        .px(10.0)
        .gap(6.0)
        .children(buttons);
    col()
        .w(WIDTH)
        .radius(RADIUS)
        .fill(P::surface())
        .child(words.child(text).children(check))
        .child(buttons)
}

/// Something to check in a [`question`], with the SVG `mark` in it if it is.
pub fn checkbox(label: impl Into<String>, mark: Option<&'static str>) -> El {
    const SIZE: f32 = 22.0;

    let square = el().size(SIZE, SIZE).shrink_by(0.0).radius(3.0).center();
    let square = match mark {
        Some(path) => square
            .fill(P::accent())
            .child(icon(path, 18.0, P::on_accent())),
        None => square.border(2.0, P::dialog_check()),
    };
    let label = paragraph(label, Typeface::scaled(14.0, SIZE), P::text_primary());
    /// How far a wave goes over the square.
    const AROUND: f32 = 8.0;
    let wide = SIZE + 2.0 * AROUND;
    let line = pressable(row().w_full().gap(12.0));
    ripple_at(line, P::ripple(), [-AROUND; 2], wide)
        .child(square)
        .child(label.shrink())
}

/// A button of a [`dialog`], and of a page where Telegram Desktop has the same one.
pub fn dialog_button(label: impl Into<String>) -> El {
    quiet(
        label,
        P::accent_text(),
        [P::dialog_hover(), P::dialog_ripple()],
    )
}

/// A button of a [`question`] that destroys something.
pub fn danger_button(label: impl Into<String>) -> El {
    quiet(
        label,
        P::danger(),
        [P::dialog_danger_hover(), P::danger_ripple()],
    )
}

/// A button saying `label` in `color`, filled with `hovered` only under the pointer; a press makes
/// a wave of the color after that.
fn quiet(label: impl Into<String>, color: Color, [hovered, wave]: [Color; 2]) -> El {
    let label = strong(label, Typeface::scaled(14.0, 20.0), color);
    let button = pressable(row().h(34.0).px(15.0).radius(Size::radius()).center())
        .fill(hovered.alpha(0.0))
        .hover_fill(hovered);
    ripple(button, wave, Size::radius()).child(label)
}

/// `dialog` in the middle of the window, over all of it, which is darker behind it.
pub fn over_window(dialog: El) -> El {
    col()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .fill(P::dim())
        .child(dialog)
}
