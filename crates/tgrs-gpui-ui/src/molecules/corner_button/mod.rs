//! A round button over the corner of the messages, with how many are unread on its edge.

use gpui::{Div, FontWeight, Pixels, Stateful, div, prelude::*, px};

use crate::{
    atoms::{button::icon, ripple::ripple, tag},
    tokens::{Face, Lettered, NightPalette as P, Size},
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
const BESIDE: Pixels = px(3.0);
/// At the sides of a count over a button.
const COUNT_X: Pixels = px(5.0);

/// The button that `look` tells of. `press` gives it what it does.
pub fn corner_button(
    look: CornerButton,
    press: impl FnOnce(Stateful<Div>) -> Stateful<Div>,
) -> Div {
    /// The button, for what is on it.
    const GROUP: &str = "corner-button";

    let color = if look.accent {
        P::accent_text()
    } else {
        P::corner_icon()
    };
    let hovered = if P::icon_hover().a == 0.0 {
        color
    } else {
        P::icon_hover()
    };
    let button = div()
        .id(look.name)
        .group(GROUP)
        .size_full()
        .rounded_full()
        .bg(P::to_down())
        .border_1()
        .border_color(P::corner_border())
        .when(!look.count_on_top, Styled::shadow_md)
        .hover(|button| button.bg(P::corner_hover()))
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .children(ripple(P::corner_ripple(), Size::corner_button() / 2.0));
    let button = match look.face {
        CornerFace::Sign(sign) => {
            let sign = div().text_color(color).child(sign);
            let sign = sign.group_hover(GROUP, move |sign| sign.text_color(hovered));
            button
                .text_size(Size::body())
                .font_weight(FontWeight::BOLD)
                .child(sign)
        }
        CornerFace::Icon(path) => {
            let icon = icon(path, Size::corner_icon().into(), color);
            button.child(icon.group_hover(GROUP, move |icon| icon.text_color(hovered)))
        }
    };
    let up = -Size::corner_count_up();
    let count = (look.count > 0).then(|| {
        if !look.count_on_top {
            let count = tag::unread_badge(look.count, false, false);
            return count.absolute().top(up).right(-BESIDE);
        }
        let (behind, of) = tag::unread_colors(false, false);
        let high = Size::corner_count();
        let count = div()
            .flex_shrink_0()
            .h(high)
            .min_w(high)
            .px(COUNT_X)
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(behind)
            .face(Face::from(Size::corner_count_text()).bold())
            .text_color(of)
            .child(look.count.to_string());
        let whole = div().absolute().top(up).left_0().right_0();
        whole.flex().justify_center().child(count)
    });
    // The line around the button would be over what is in it
    div()
        .relative()
        .size(Size::corner_button())
        .child(press(button))
        .children(count)
}
