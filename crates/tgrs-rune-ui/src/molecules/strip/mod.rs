//! The lines about a message that is somewhere else: the one replied to or edited over the
//! text being written, and the pinned ones.

use rune::{El, col, el, row};

use crate::{
    atoms::{
        button::{PanelButton, PanelLook, panel_button, pressable},
        label::{line, strong_line},
    },
    icons::icon,
    tokens::{NightPalette as P, Size},
};

#[cfg(test)]
mod tests;

/// How many parts of a pinned message's bar are seen at once.
const SHOWN_PARTS: usize = 4;
/// How strong the color of those of the others is.
const OTHER_PART: f32 = 1.0 / 3.0;

/// `title` over what the message says, with `gap` between them.
pub fn strip_words(title: &str, says: &str, gap: f32) -> El {
    let says = (!says.is_empty()).then(|| line(says, Size::strip_text(), P::strip_text()));
    col()
        .grow(1.0)
        .shrink()
        .gap(gap)
        .child(strong_line(title, Size::strip_text(), P::accent_text()))
        .children(says)
}

/// The button of a line, with the SVG at `path` drawn `size` wide; it takes the same room
/// whatever that is.
pub fn strip_button(path: &'static str, size: f32) -> El {
    let color = Some(P::strip_button()).filter(|color| color.a > 0.0);
    let button = PanelButton {
        icon: Some(path),
        color,
        ..PanelButton::default()
    };
    let room = Size::strip_button() + 2.0 * Size::strip_button_padding();
    let look = PanelLook {
        icon: size,
        padding: [((room - size) / 2.0).max(0.0); 2],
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
        .child(strip_words(title, says, Size::banner_line_gap()).pb(Size::strip_bottom()))
        .child(button);
    match Size::banner_height() {
        height if height > 0.0 => whole.h(height).shrink_by(0.0),
        _ => whole,
    }
}

/// One of the pinned messages in `place`: `title` over what it says, after `bar` and before
/// `button`.
pub fn pinned(place: El, bar: El, title: &str, says: &str, button: El) -> El {
    let marked = row()
        .grow(1.0)
        .shrink()
        .items_center()
        .pb(Size::strip_bottom())
        .gap(Size::pinned_bar_gap())
        .child(bar)
        .child(strip_words(title, says, Size::pinned_line_gap()));
    pressable(place)
        .label(title)
        .pl(Size::pinned_left())
        .pr(Size::pinned_right())
        .gap(Size::pinned_gap())
        .fill(P::pinned_bg())
        .hover_fill(P::surface_hover())
        .child(marked)
        .child(button)
}

/// The bar beside a pinned message.
pub fn pinned_bar() -> El {
    let width = Size::pinned_bar();
    bar_part(width, Size::pinned_bar_height()).radius((width / 2.0).max(2.0))
}

fn bar_part(width: f32, height: f32) -> El {
    el().w(width).h(height).shrink_by(0.0).fill(P::pinned_bar())
}

/// The bar beside a pinned message with a part for each of `count`, from the oldest at the top;
/// that of the shown one, the `shown`th from there, stands out. Four fit.
pub fn pinned_bar_of(shown: usize, count: usize) -> El {
    let [width, height] = [Size::pinned_bar(), Size::pinned_bar_height()];
    let BarParts { size, scrolled } = BarParts::new(shown, count, height, width);
    let parts = (0..count).filter_map(|at| {
        let top = at as f32 * (size + width) - scrolled;
        let seen = top < height && top + size > 0.0;
        let part = bar_part(width, size).radius(width / 2.0);
        let part = if at == shown {
            part
        } else {
            part.fill(P::pinned_bar().alpha(OTHER_PART))
        };
        seen.then(|| part.absolute(0.0, top).key(format!("part {at}")))
    });
    let bar = el().w(width).h(height).shrink_by(0.0).children(parts);
    if count > SHOWN_PARTS {
        bar.clip_y()
    } else {
        bar
    }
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
