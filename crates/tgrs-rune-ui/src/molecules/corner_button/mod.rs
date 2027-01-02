//! A round button over the corner of the messages, with how many are unread on its edge.

use rune::{El, el, row};

use crate::{
    atoms::{button::pressable, label::strong, ripple::ripple, tag},
    icons::icon,
    tokens::{NightPalette as P, Size},
};

/// What is on a button over the messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CornerFace {
    /// These letters.
    Sign(&'static str),
    /// The SVG there.
    Icon(&'static str),
}

/// A button over the messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CornerButton {
    /// What it is.
    pub name: &'static str,
    /// What is on it.
    pub face: CornerFace,
    /// That is in the accent color.
    pub accent: bool,
    /// How many are unread; not shown if 0.
    pub count: i32,
    /// That is at the middle of its top, and not in its corner.
    pub count_on_top: bool,
}

/// How far a count in the corner of a button stands out at its right.
const BESIDE: f32 = 3.0;
/// At the sides of a count over a button.
const COUNT_X: f32 = 5.0;

/// The button that `look` tells of.
pub fn corner_button(look: CornerButton) -> El {
    let size = Size::corner_button();
    let color = if look.accent {
        P::accent_text()
    } else {
        P::corner_icon()
    };
    let face = match look.face {
        CornerFace::Sign(sign) => strong(sign, Size::body(), color),
        CornerFace::Icon(path) => icon(path, Size::corner_icon(), color),
    };
    let button = pressable(el().size(size, size).center())
        .key(look.name)
        .label(look.name)
        .radius(size / 2.0)
        .fill(P::to_down())
        .hover_fill(P::corner_hover())
        .border(1.0, P::corner_border());
    let button = ripple(button, P::corner_ripple(), size / 2.0);
    let hovered = P::icon_hover();
    let button = if hovered.a > 0.0 {
        button.hover_group().child(face.group_color(hovered))
    } else {
        button.child(face)
    };
    if look.count == 0 {
        return button;
    }
    let count = look.count.to_string();
    let (behind, of) = tag::unread_colors(false, false);
    let up = Some(-Size::corner_count_up());
    button.child(if look.count_on_top {
        let high = Size::corner_count();
        let count = strong(count, Size::corner_count_text(), of);
        let count = el().h(high).min_w(high).px(COUNT_X).center().child(count);
        let count = count.radius(high / 2.0).fill(behind).shrink_by(0.0);
        let whole = row().justify_center().child(count);
        whole.pin(Some(0.0), up, Some(0.0), None)
    } else {
        tag::badge(count, behind, of).pin(None, up, Some(-BESIDE), None)
    })
}
