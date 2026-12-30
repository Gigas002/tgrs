//! The lines about a message that is somewhere else: the one replied to or edited over the
//! text being written, and the pinned ones.

use rune::{El, col, row};

use crate::{
    atoms::{
        button::{PanelButton, PanelLook, panel_button},
        label::{line, strong_line},
    },
    icons::icon,
    tokens::{NightPalette as P, Size},
};

/// `title` over what the message says, with `gap` between them.
pub fn strip_words(title: &str, says: &str, gap: f32) -> El {
    let says = (!says.is_empty()).then(|| line(says, Size::strip_text(), P::strip_text()));
    col()
        .grow(1.0)
        .shrink()
        .pb(Size::strip_bottom())
        .gap(gap)
        .child(strong_line(title, Size::strip_text(), P::accent_text()))
        .children(says)
}

/// The button of a line, with the SVG at `path`.
pub fn strip_button(path: &'static str) -> El {
    let color = Some(P::strip_button()).filter(|color| color.a > 0.0);
    let button = PanelButton {
        icon: Some(path),
        color,
        ..PanelButton::default()
    };
    let look = PanelLook {
        icon: Size::strip_button(),
        padding: [Size::strip_button_padding(); 2],
    };
    panel_button(button, look).key(path)
}

/// The line over the text being written: `title` over what the message says, with the SVG at
/// `path` before them if the theme has it there, and `button` after.
pub fn banner(path: &'static str, title: &str, says: &str, button: El) -> El {
    let size = Size::banner_icon();
    let mark = (size > 0.0).then(|| {
        icon(path, size, P::strip_icon())
            .shrink_by(0.0)
            .mr(Size::banner_icon_gap() - Size::banner_gap())
    });
    let whole = row()
        .pl(Size::banner_left())
        .pr(Size::banner_right())
        .py(Size::banner_y())
        .gap(Size::banner_gap())
        .items_center()
        .fill(P::surface())
        .children(mark)
        .child(strip_words(title, says, Size::banner_line_gap()))
        .child(button);
    match Size::banner_height() {
        height if height > 0.0 => whole.h(height).shrink_by(0.0),
        _ => whole,
    }
}
