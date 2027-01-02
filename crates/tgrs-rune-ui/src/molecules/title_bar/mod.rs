//! The bar at the top of a window with a frame of its own, as Telegram Desktop has one
//! (`Ui::Platform::DefaultTitleWidget`).

use rune::{El, el, row};

use crate::{
    icons::icon,
    tokens::{NightPalette as P, Size},
};

/// The drawing of a button, whose lines are in the middle of it.
const ICON: f32 = 24.0;

/// The bar with its `buttons` at the right; the rest of it moves the window, and two presses
/// there let it fill the screen or not. The window is the one that is used if `active`. What is
/// open over the window doesn't keep anyone from any of that.
pub fn title_bar(active: bool, buttons: impl IntoIterator<Item = El>) -> El {
    let fill = if active {
        P::title()
    } else {
        P::title_inactive()
    };
    row()
        .key("window-title")
        .w_full()
        .h(Size::title_bar())
        .shrink_by(0.0)
        .justify_end()
        .fill(fill)
        .window_drag()
        .modal_exempt(true)
        .children(buttons)
}

/// A button of the bar with the SVG at `path`, to give a press handler to; whether it `closes`
/// the window. As the buttons of other windows it can't get the focus.
pub fn title_button(path: &'static str, label: &str, closes: bool) -> El {
    let (hovered, behind) = if closes {
        (P::title_close_icon(), P::title_close())
    } else {
        (P::title_icon_hover(), P::title_hover())
    };
    let drawing = icon(path, ICON, P::title_icon()).group_color(hovered);
    el().key(label)
        .role("button")
        .label(label)
        .w(Size::title_button())
        .h_full()
        .shrink_by(0.0)
        .center()
        .fill(behind.alpha(0.0))
        .hover_fill(behind)
        .hover_group()
        .child(drawing)
}
